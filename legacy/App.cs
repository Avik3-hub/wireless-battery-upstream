using System;
using System.Collections.Generic;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Forms;
using System.Web.Script.Serialization;

static class Program {
 public static string Root=AppDomain.CurrentDomain.BaseDirectory;
 public static string DataRoot=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"Wireless Battery");
 public static string DataPath(string name){Directory.CreateDirectory(DataRoot);return Path.Combine(DataRoot,name);}
 static void PrepareData(){Directory.CreateDirectory(DataRoot);foreach(var name in new[]{"settings.json","battery-report.json"}){string oldPath=Path.Combine(Root,name),newPath=DataPath(name);try{if(!File.Exists(newPath)&&File.Exists(oldPath))File.Copy(oldPath,newPath);}catch{}}}
 public static List<BatteryState> SavedReadings(){try{return new JavaScriptSerializer().Deserialize<List<BatteryState>>(File.ReadAllText(DataPath("battery-report.json")))??new List<BatteryState>();}catch{return new List<BatteryState>();}}
 [STAThread] static void Main(string[] args) {
  if(args.Contains("--scan")) {try{var all=Native.Scan();File.WriteAllText(Path.Combine(Root,"devices.txt"),string.Join(Environment.NewLine,all.Select(x=>x.ToString())));var states=Batteries.Poll(all);File.WriteAllText(Path.Combine(Root,"battery-report.json"),new JavaScriptSerializer().Serialize(states));}catch(Exception e){File.WriteAllText(Path.Combine(Root,"scan-error.txt"),e.ToString());Environment.ExitCode=1;}return;}
  if(args.Contains("--render")){var values=new JavaScriptSerializer().Deserialize<List<BatteryState>>(File.ReadAllText(Path.Combine(Root,"battery-report.json"))).Where(x=>x.Key!="keyboard"||x.Percent>=0).OrderBy(x=>x.Kind=="Kulaklık"?0:1).ToList();using(var bmp=new Bitmap((int)Math.Ceiling(Widget.StripWidthDip(values)),44)){using(var g=Graphics.FromImage(bmp)){g.Clear(Color.FromArgb(24,24,24));Widget.DrawStrip(g,bmp.Size,values);}bmp.Save(Path.Combine(Root,"taskbar-preview.png"));}return;}
  if(args.Contains("--report")){var hid=Native.Scan();File.WriteAllText(Path.Combine(Root,"device-report.txt"),DeviceReport.Build(hid,Batteries.Poll(hid),Updates.Current.ToString(),Environment.OSVersion.VersionString)+Environment.NewLine+Environment.NewLine+DeviceReport.Listen(hid,DeviceReport.ListenSeconds*1000));return;}
  if(args.Contains("--test")){Environment.ExitCode=RegressionChecks.Run();return;}
  PrepareData();
  using(var exitSignal=new EventWaitHandle(false,EventResetMode.AutoReset,"Local\\WirelessBatteryExit"))
  using(var menuSignal=new EventWaitHandle(false,EventResetMode.AutoReset,"Local\\WirelessBatteryOpenMenu")){
   if(args.Contains("--exit")){exitSignal.Set();return;}
   string updatedFrom=args.FirstOrDefault(x=>x.StartsWith("--updated-from="));
   if(!args.Contains("--background")&&updatedFrom==null)menuSignal.Set();
   bool first;using(var mutex=new Mutex(true,"Local\\WirelessBatteryMonitor",out first)){
    if(!first)return;
    Application.EnableVisualStyles();Application.SetCompatibleTextRenderingDefault(false);
    Application.Run(new BatteryApp(exitSignal,menuSignal,updatedFrom));
   }
  }
 }
}
class BatteryApp:ApplicationContext {
 AppNotice notice;ContextMenuStrip menu;WidgetManager widgets;UserSettings settings=UserSettings.Load();List<ToolStripItem> deviceItems=new List<ToolStripItem>();ToolStripSeparator devicesStart;
 System.Windows.Forms.Timer timer,exitTimer;EventWaitHandle exitSignal;bool busy;bool disposed;List<BatteryState> states=new List<BatteryState>();HashSet<string> alerts=new HashSet<string>();
 MenuToggle menuToggle;
 public BatteryApp(EventWaitHandle signal,EventWaitHandle menuSignal,string updatedFrom=null){
  exitSignal=signal;
  states=Batteries.MergeReadings(new BatteryState[0],Program.SavedReadings(),DateTime.Now,false);menu=new ContextMenuStrip();
  menu.Items.Add("Wireless Battery").Enabled=false;menu.Items.Add(new ToolStripSeparator());
  var toggle=new ToolStripMenuItem(L.TaskbarIndicator){Checked=settings.ShowWidget,CheckOnClick=true};
  toggle.CheckedChanged+=(s,e)=>{settings.ShowWidget=toggle.Checked;settings.Save();ApplyVisibility();};
  menu.Items.Add(toggle);
  displayMenu=new ToolStripMenuItem(L.TaskbarDisplay);
  menu.Items.Add(displayMenu);
  menu.Opened+=(s,e)=>{
   var itemBounds=menu.RectangleToScreen(displayMenu.Bounds);
   var workingArea=Screen.FromRectangle(menu.Bounds).WorkingArea;
   int width=displayMenu.DropDown.GetPreferredSize(Size.Empty).Width;
   displayMenu.DropDownDirection=MenuToggle.SubmenuDirection(itemBounds,width,workingArea);
  };
  menu.Items.Add(new ToolStripSeparator());
  try{Autostart.Set(settings.StartWithWindows);}catch{settings.StartWithWindows=false;}
  var startup=new ToolStripMenuItem(L.StartWithWindows){Checked=Autostart.IsEnabled(),CheckOnClick=true};
  bool changingStartup=false;
  startup.CheckedChanged+=(s,e)=>{if(changingStartup)return;try{Autostart.Set(startup.Checked);settings.StartWithWindows=startup.Checked;settings.Save();}catch{changingStartup=true;startup.Checked=Autostart.IsEnabled();changingStartup=false;Balloon("Wireless Battery",L.StartupError,ToolTipIcon.Warning,null);}};
  menu.Items.Add(startup);
  updateItem=new ToolStripMenuItem(L.CheckUpdates);updateItem.Click+=(s,e)=>{if(available!=null)InstallUpdate(available);else CheckUpdates(true);};menu.Items.Add(updateItem);
  menu.Items.Add(L.DeviceReport,null,(s,e)=>CopyDeviceReport());
  // Device entries are inserted between devicesStart and the separator after it.
  devicesStart=new ToolStripSeparator();menu.Items.Add(devicesStart);menu.Items.Add(new ToolStripSeparator());
  menu.Items.Add(L.Refresh,null,(s,e)=>Refresh());
  menu.Items.Add(new ToolStripSeparator());menu.Items.Add(L.Exit,null,(s,e)=>ExitThread());
  // Device entries are rebuilt right before showing, so the menu size used for placement is final.
  menuToggle=new MenuToggle(menu){BeforeShow=()=>{RebuildDisplayMenu();RebuildDeviceMenu();if(settings.CheckUpdates&&(DateTime.UtcNow-lastUpdateCheck).TotalMinutes>=5)CheckUpdates(false,false);}};
  widgets=new WidgetManager(menuToggle,settings.ShowWidget);
  ApplyVisibility();
  timer=new System.Windows.Forms.Timer{Interval=60000};timer.Tick+=(s,e)=>Refresh();timer.Start();Refresh();
  exitTimer=new System.Windows.Forms.Timer{Interval=250};exitTimer.Tick+=(s,e)=>{if(exitSignal.WaitOne(0))ExitThread();else if(menuSignal.WaitOne(0))menuToggle.Open();};exitTimer.Start();
  // First automatic check shortly after start, then every six hours.
  Version previous;
  if(updatedFrom!=null&&Version.TryParse(updatedFrom.Substring("--updated-from=".Length),out previous)&&Updates.Current>previous){
   updatedTimer=new System.Windows.Forms.Timer{Interval=2000};updatedTimer.Tick+=(s,e)=>{updatedTimer.Stop();Balloon("Wireless Battery",L.UpdateCompleted(Updates.Current.ToString()),ToolTipIcon.Info,null);};updatedTimer.Start();
  }
  updateTimer=new System.Windows.Forms.Timer{Interval=30000};updateTimer.Tick+=(s,e)=>{updateTimer.Interval=6*60*60*1000;if(settings.CheckUpdates)CheckUpdates(false);};updateTimer.Start();
 }
 ToolStripMenuItem updateItem,displayMenu;UpdateInfo available;bool checkingUpdates;System.Windows.Forms.Timer updateTimer,updatedTimer;
 void Balloon(string title,string text,ToolTipIcon icon,string url){
  if(notice!=null)notice.Close();
  var update=url==null?null:available;
  notice=new AppNotice(title,text,icon,update==null?(Action)null:()=>InstallUpdate(update));
  notice.FormClosed+=(s,e)=>notice=null;
  notice.Show();
 }
 // Copies a list of connected HID devices (IDs, report sizes and product
 // names only: no paths, serials or Bluetooth names) to the clipboard.
 async void CopyDeviceReport(){
  string report;
  Balloon("Wireless Battery",L.DeviceReportListening(DeviceReport.ListenSeconds),ToolTipIcon.Info,null);
  try{var snapshot=states.Where(x=>!x.Stale||!x.Dimmed).ToList();report=await Task.Run(()=>{var hid=Native.Scan();return DeviceReport.Build(hid,snapshot,Updates.Current.ToString(),Environment.OSVersion.VersionString)+Environment.NewLine+Environment.NewLine+DeviceReport.Listen(hid,DeviceReport.ListenSeconds*1000);});}
  catch(Exception e){report="Wireless Battery "+Updates.Current+Environment.NewLine+"Scan failed: "+e.GetType().Name;}
  if(disposed)return;
  try{Clipboard.SetText(report);}catch{Balloon("Wireless Battery",L.DeviceReportError,ToolTipIcon.Warning,null);return;}
  Balloon("Wireless Battery",L.DeviceReportCopied,ToolTipIcon.Info,null);
 }
 static void OpenRelease(string url){if(!Updates.IsSafeReleaseUrl(url))url=Updates.ReleasesPage;try{System.Diagnostics.Process.Start(url);}catch{}}
 bool installingUpdate;
 async void InstallUpdate(UpdateInfo info){
  if(installingUpdate||disposed)return;installingUpdate=true;updateItem.Enabled=false;
  try{
   Balloon("Wireless Battery",L.InstallingUpdate,ToolTipIcon.Info,null);
   string installer=await Task.Run(()=>Updates.DownloadVerified(info));if(disposed)return;
   // Upgrade this installation, including a writable portable directory.
   var start=new System.Diagnostics.ProcessStartInfo(installer,"/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /AUTORESTART=1 /FROMVERSION="+Updates.Current+" /DIR=\""+Program.Root.TrimEnd('\\')+"\""){UseShellExecute=true};
   System.Diagnostics.Process.Start(start);
  }catch(Exception e){if(!disposed)Balloon("Wireless Battery",L.InstallUpdateError,ToolTipIcon.Warning,null);try{File.WriteAllText(Program.DataPath("update-error.txt"),e.ToString());}catch{}}
  finally{installingUpdate=false;if(!disposed)updateItem.Enabled=true;}
 }
 DateTime lastUpdateCheck=DateTime.MinValue;
 async void CheckUpdates(bool manual,bool notify=true){
  if(checkingUpdates||installingUpdate||disposed)return;checkingUpdates=true;
  try{
   var found=await Task.Run(()=>Updates.Check());if(disposed)return;lastUpdateCheck=DateTime.UtcNow;
   if(found==null){available=null;updateItem.Text=manual?L.UpToDate(Updates.Current.ToString()):L.CheckUpdates;return;}
   available=found;updateItem.Text=L.DownloadUpdate(found.Version.ToString());
   if(manual){InstallUpdate(found);return;}
   if(notify&&settings.NotifiedUpdate!=found.Tag){settings.NotifiedUpdate=found.Tag;settings.Save();Balloon("Wireless Battery",L.UpdateAvailable(found.Version.ToString()),ToolTipIcon.Info,found.Url);}
  }catch(Exception e){if(manual&&!disposed)Balloon("Wireless Battery",L.UpdateError,ToolTipIcon.Warning,null);try{File.WriteAllText(Program.DataPath("update-error.txt"),e.ToString());}catch{}}
  finally{checkingUpdates=false;}
 }
 void RebuildDisplayMenu(){
  while(displayMenu.DropDownItems.Count>0)displayMenu.DropDownItems[0].Dispose();
  var displays=Screen.AllScreens.Select(screen=>screen.DeviceName).OrderBy(Taskbars.DisplayNumber).ToArray();
  foreach(string display in displays)AddDisplayOption(DisplayLabel(display),display);
  if(settings.TaskbarDisplays!=null)
   foreach(string display in settings.TaskbarDisplays.Except(displays,StringComparer.OrdinalIgnoreCase))
    AddDisplayOption(L.DisplayDisconnected(DisplayLabel(display)),display);
  if(displayMenu.DropDownItems.Count>0)displayMenu.DropDownItems.Add(new ToolStripSeparator());
  AddDisplayOption(L.AllDisplays,null);
 }
 static string DisplayLabel(string deviceName){
  int number=Taskbars.DisplayNumber(deviceName);
  return L.DisplayOption(number>0?number.ToString():deviceName);
 }
 void AddDisplayOption(string label,string deviceName){
  var option=new ToolStripMenuItem(label){
   Checked=Taskbars.IsDisplayOptionChecked(settings.TaskbarDisplays,deviceName)
  };
  option.Click+=(s,e)=>{
   settings.TaskbarDisplays=deviceName==null?null:
    Taskbars.ToggleDisplay(settings.TaskbarDisplays,deviceName);
   settings.Save();
   ApplyVisibility();
  };
  displayMenu.DropDownItems.Add(option);
 }
 void RebuildDeviceMenu(){
  foreach(var item in deviceItems){menu.Items.Remove(item);item.Dispose();}deviceItems.Clear();int index=menu.Items.IndexOf(devicesStart)+1;
  foreach(var state in states.OrderBy(x=>x.Stale&&x.Dimmed).ThenBy(x=>x.Name)){
   string key=state.Key;var entry=new ToolStripMenuItem(state.Name+"  "+state.Level){Checked=settings.IsShown(state),ToolTipText=Widget.DeviceTooltip(state)};
   entry.Click+=(s,e)=>{settings.SetShown(key,!entry.Checked);entry.Checked=settings.IsShown(state);ApplyVisibility();};
   menu.Items.Insert(index++,entry);deviceItems.Add(entry);
  }
  if(deviceItems.Count==0){var item=new ToolStripMenuItem(L.NoDevices){Enabled=false};menu.Items.Insert(index++,item);deviceItems.Add(item);}
 }
 void ApplyVisibility(){
  widgets.Update(states.Where(settings.IsShown).ToList(),settings.ShowWidget,settings.TaskbarDisplays);
 }
 async void Refresh(){if(busy||disposed)return;busy=true;try{
   var knownMouse=states.Find(x=>x.Key=="mouse"&&x.Percent>=0);
   string mouseName=knownMouse==null?null:knownMouse.Name;
   var next=await Task.Run(()=>Batteries.Poll(Native.Scan(),mouseName));
   if(disposed)return;
   states=Batteries.MergeReadings(next,states,DateTime.Now,true);
   foreach(var s in states){
    if(s.Stale||s.Dimmed)continue;
    if(settings.IsShown(s)&&s.Percent>=0&&s.Percent<=15&&!s.Charging&&alerts.Add(s.Key))Balloon(s.Name,L.LowBattery(s.Level),ToolTipIcon.Warning,null);
    if(s.Charging||s.Percent>25)alerts.Remove(s.Key);
   }
   ApplyVisibility();
   File.WriteAllText(Program.DataPath("battery-report.json"),new JavaScriptSerializer().Serialize(states));
  }catch(Exception e){if(!disposed){try{File.WriteAllText(Program.DataPath("error.txt"),e.ToString());}catch{}}}finally{busy=false;}}
 protected override void ExitThreadCore(){disposed=true;timer.Dispose();exitTimer.Dispose();updateTimer.Dispose();if(updatedTimer!=null)updatedTimer.Dispose();if(notice!=null)notice.Close();widgets.Dispose();menu.Dispose();base.ExitThreadCore();}
}

// Lightweight notifications work in both the installed and portable app without a tray entry.
sealed class AppNotice:Form {
 readonly System.Windows.Forms.Timer timeout;
 protected override bool ShowWithoutActivation {get{return true;}}
 protected override CreateParams CreateParams {
  get {var p=base.CreateParams;p.ExStyle|=0x08000000;return p;}
 }
 public AppNotice(string title,string text,ToolTipIcon icon,Action activate){
  ShowInTaskbar=false;TopMost=true;StartPosition=FormStartPosition.Manual;FormBorderStyle=FormBorderStyle.None;
  AutoScaleMode=AutoScaleMode.Dpi;
  BackColor=SystemColors.Window;ForeColor=SystemColors.WindowText;
  AccessibleName=title;
  var layout=new TableLayoutPanel{Dock=DockStyle.Fill,ColumnCount=1,RowCount=2,Padding=new Padding(12),CellBorderStyle=TableLayoutPanelCellBorderStyle.None};
  layout.RowStyles.Add(new RowStyle(SizeType.Absolute,24));
  layout.RowStyles.Add(new RowStyle(SizeType.Percent,100));
  var heading=new Label{Text=title,Dock=DockStyle.Fill,AutoEllipsis=true,
   ForeColor=icon==ToolTipIcon.Warning?SystemColors.HotTrack:SystemColors.WindowText};
  var body=new Label{Text=text,Dock=DockStyle.Fill};
  layout.Controls.Add(heading,0,0);layout.Controls.Add(body,0,1);Controls.Add(layout);
  var area=Screen.FromPoint(Cursor.Position).WorkingArea;
  int width=Math.Min(370,area.Width-24);
  int height=TextRenderer.MeasureText(text,Font,new Size(width-34,0),TextFormatFlags.WordBreak).Height+54;
  Bounds=new Rectangle(area.Right-width-12,area.Bottom-height-12,width,height);
  EventHandler click=(s,e)=>{Close();if(activate!=null)activate();};
  foreach(Control control in new Control[]{this,layout,heading,body}){
   control.Click+=click;
   if(activate!=null)control.Cursor=Cursors.Hand;
  }
  timeout=new System.Windows.Forms.Timer{Interval=activate==null?6000:10000};
  timeout.Tick+=(s,e)=>Close();
  Shown+=(s,e)=>timeout.Start();
 }
 protected override void Dispose(bool disposing){if(disposing)timeout.Dispose();base.Dispose(disposing);}
}

// Shared by every taskbar indicator: while the menu is open,
// any left or right click on them only closes it; a right click opens it only
// when it was closed at the moment the button went down.
class MenuToggle {
 readonly ContextMenuStrip menu;DateTime closedAt=DateTime.MinValue;bool openAtPress;
 // The menu may auto-close on the same mouse-down just before we see it.
 public const double CloseGraceMs=300;
 public MenuToggle(ContextMenuStrip context){menu=context;menu.Closed+=(s,e)=>closedAt=DateTime.UtcNow;}
 public bool IsOpen {get{return menu.Visible;}}
 public static bool WasOpen(bool visible,double msSinceClosed){return visible||msSinceClosed<CloseGraceMs;}
 public static bool ShouldOpen(MouseButtons button,bool openAtPress,bool visible){return button==MouseButtons.Right&&!openAtPress&&!visible;}
 public void Press(){openAtPress=WasOpen(menu.Visible,(DateTime.UtcNow-closedAt).TotalMilliseconds);if(menu.Visible)menu.Close(ToolStripDropDownCloseReason.AppClicked);}
 public Action BeforeShow;
 public void Release(MouseButtons button){if(ShouldOpen(button,openAtPress,menu.Visible))ShowAt(Cursor.Position);}
 public void Open(){if(!menu.Visible)ShowAt(Cursor.Position);}
 // Keeps the whole menu on the monitor that was clicked. Left to itself,
 // WinForms can push it onto a neighbouring monitor near a screen edge.
 public static Point MenuOrigin(Point cursor,Size menu,Rectangle screen){
  int x=Math.Max(screen.Left,Math.Min(cursor.X,screen.Right-menu.Width));
  int y=cursor.Y-menu.Height;if(y<screen.Top)y=Math.Max(screen.Top,Math.Min(cursor.Y,screen.Bottom-menu.Height));
  return new Point(x,y);
 }
 public static ToolStripDropDownDirection SubmenuDirection(Rectangle item,int width,Rectangle screen){
  int rightSpace=screen.Right-item.Right;
  int leftSpace=item.Left-screen.Left;
  return width>rightSpace&&leftSpace>rightSpace?ToolStripDropDownDirection.Left:ToolStripDropDownDirection.Right;
 }
 void ShowAt(Point cursor){
  if(BeforeShow!=null)BeforeShow();
  menu.PerformLayout();var size=menu.GetPreferredSize(Size.Empty);
  menu.Show(MenuOrigin(cursor,size,Screen.FromPoint(cursor).Bounds),ToolStripDropDownDirection.BelowRight);
 }
}

static class DeviceReport {
 public const int ListenSeconds=10;
 static readonly ushort[] SupportedVendors={0x046D,0x1038,0x3554,0x373B};
 // Vendor-defined input channels of devices we cannot read yet. Many headset
 // dongles push their status there on their own, so listening alone can
 // reveal where the battery level sits.
 public static bool IsListenCandidate(HidInfo x) {
  if(x==null||x.Input<8)return false;
  // The Fuxi-H3 vendor channel uses a page below the usual diagnostic range.
  if(x.Vid==0x040B&&x.Pid==0x0897&&x.Page==0xF100&&x.Usage==0&&x.Input==9)return true;
  return x.Page>=0xFF00&&Array.IndexOf(SupportedVendors,x.Vid)<0;
 }
 public static string Hex(byte[] data){
  int n=data.Length;while(n>1&&data[n-1]==0)n--;
  var parts=new string[n];for(int i=0;i<n;i++)parts[i]=data[i].ToString("X2");
  return string.Join(" ",parts)+(n<data.Length?" (+"+(data.Length-n)+" x 00)":"");
 }
 // Listen only: opens each candidate channel and reads what the device sends.
 // Nothing is ever written to the device.
 public static string Listen(List<HidInfo> hid,int ms){
  var targets=hid.Where(IsListenCandidate).GroupBy(x=>x.Path).Select(g=>g.First()).ToList();
  var lines=new List<string>{"Listen-only capture ("+(ms/1000)+" s, nothing sent to devices):"};
  if(targets.Count==0){lines.Add("  (no unsupported vendor channels)");return string.Join(Environment.NewLine,lines);}
  var results=new string[targets.Count];
  Parallel.For(0,targets.Count,i=>{
   var x=targets[i];var head=string.Format("  {0:X4}:{1:X4} {2:X4}:{3:X4} in={4}",x.Vid,x.Pid,x.Page,x.Usage,x.Input);
   try{using(var d=new HidChannel(x,readOnly:true)){
    if(!d.Valid){results[i]=head+": cannot open";return;}
    var seen=new List<string>();int total=0;var watch=System.Diagnostics.Stopwatch.StartNew();
    while(watch.ElapsedMilliseconds<ms){var r=d.Read((int)Math.Min(1000,ms-watch.ElapsedMilliseconds));if(r==null)continue;total++;string h=Hex(r);if(!seen.Contains(h)&&seen.Count<20)seen.Add(h);}
    var block=new List<string>{head+": "+total+" reports, "+seen.Count+" distinct"};foreach(var h in seen)block.Add("    "+h);
    results[i]=string.Join(Environment.NewLine,block);
   }}catch(Exception e){results[i]=head+": "+e.GetType().Name;}
  });
  lines.AddRange(results);return string.Join(Environment.NewLine,lines);
 }
 public static string Build(List<HidInfo> hid,List<BatteryState> states,string version,string windows) {
  var lines=new List<string>{"Wireless Battery "+version,windows,"","Detected:"};
  foreach(var s in states)lines.Add("  "+s.Kind+" | "+s.Level+" | "+Widget.DeviceSource(s)+(Widget.DeviceSource(s)=="Windows Bluetooth"?"":" | "+s.Name));
  if(states.Count==0)lines.Add("  (none)");
  lines.Add("");lines.Add("HID (VID:PID page:usage sizes product):");
  // Product strings come from the device firmware; Path holds instance IDs and is left out.
  foreach(var line in hid.Select(x=>"  "+x.ToString()).Distinct().OrderBy(x=>x))lines.Add(line);
  return string.Join(Environment.NewLine,lines);
 }
}
