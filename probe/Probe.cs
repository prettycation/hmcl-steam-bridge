using System;
using System.IO;
using System.Text;
using System.Drawing;
using System.Diagnostics;
using System.Windows.Forms;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Web.Script.Serialization;

static class Steam {
    const string dll = "steam_api64.dll";
    const CallingConvention cc = CallingConvention.Cdecl;
    [DllImport(dll, CallingConvention=cc)] 
    internal static extern int SteamAPI_InitFlat([Out] byte[] message);
    [DllImport(dll, CallingConvention=cc)] internal static extern void SteamAPI_Shutdown();
    [DllImport(dll, CallingConvention=cc)] internal static extern void SteamAPI_RunCallbacks();
    [DllImport(dll, CallingConvention=cc)] internal static extern IntPtr SteamAPI_SteamFriends_v018();
    [DllImport(dll, CallingConvention=cc)] internal static extern IntPtr SteamAPI_SteamUtils_v011();
    [DllImport(dll, CallingConvention=cc)] internal static extern uint SteamAPI_ISteamUtils_GetAppID(IntPtr self);
    [DllImport(dll, CallingConvention=cc)] internal static extern void SteamAPI_ISteamFriends_ClearRichPresence(IntPtr self);
    [DllImport(dll, CallingConvention=cc, ExactSpelling=true)] [return:MarshalAs(UnmanagedType.I1)]
    internal static extern bool SteamAPI_ISteamFriends_SetRichPresence(IntPtr self,string key,string value);
}

sealed class Probe : Form {
    readonly Label info=new Label(), note=new Label();
    readonly ComboBox title=new ComboBox(), profile=new ComboBox();
    readonly CheckBox split=new CheckBox(),extra=new CheckBox();
    readonly bool[] prefixes=new bool[3];
    Process helper;
    uint target;
    string token,field;
    bool separate,offlineTest;
    static readonly uint[] targets={1085660,4000,730};
    static readonly string[] tokens={"#RichStatus","#Status_Generic","#bcast_Score"};
    static readonly string[] fields={"status","generic","score"};
    readonly TextBox answer=new TextBox();
    readonly Button next=new Button();
    readonly Timer tick=new Timer{Interval=100};
    readonly Stopwatch age=Stopwatch.StartNew(), phaseClock=new Stopwatch();
    readonly string folder=AppDomain.CurrentDomain.BaseDirectory;
    readonly string gameId=Environment.GetEnvironmentVariable("SteamGameId")??"";
    readonly string initialApp=Environment.GetEnvironmentVariable("SteamAppId")??"";
    readonly string[] titles=new string[3], codes=new string[3];
    readonly bool[] matched=new bool[3], accepted=new bool[3];
    bool initialized,done;
    IntPtr friends;
    uint app;
    int phase;
    string expected="";


    Probe(){
        Text="Minecraft  |  Steam 好友端验证";
        Font=new Font("Microsoft YaHei UI",10);
        AutoScaleMode=AutoScaleMode.Dpi;
        ClientSize=new Size(590,418);
        FormBorderStyle=FormBorderStyle.FixedDialog;
        MaximizeBox=false;
        StartPosition=FormStartPosition.CenterScreen;
        info.SetBounds(22,16,550,92);
        title.SetBounds(22,114,544,32);
        title.DropDownStyle=ComboBoxStyle.DropDownList;
        title.Items.AddRange(new object[]{"Minecraft","Counter-Strike 2","Destiny 2","Garry's Mod","其他游戏名称","没有游戏名称"});
        answer.SetBounds(22,152,544,32);
        profile.SetBounds(22,152,544,32);
        profile.DropDownStyle=ComboBoxStyle.DropDownList;
        profile.Items.AddRange(new object[]{"Destiny 2 (1085660) · 纯文本","Garry's Mod (4000) · 纯文本","CS2 (730) · 对照，可能显示“得分”前缀"});
        profile.SelectedIndex=0;
        split.SetBounds(22,190,544,30);split.Checked=true;
        split.Text="独立进程发布状态（取消勾选则在原进程发布）";
        extra.SetBounds(22,190,544,30);extra.Text="好友看到状态行还有额外文字（例如得分、地图或模式）";
        note.SetBounds(22,232,547,105);
        next.SetBounds(22,350,544,44);
        Controls.AddRange(new Control[]{info,title,answer,note,next,profile,split,extra});
        next.Click+=(s,e)=>Advance();
        FormClosed+=(s,e)=>Stop();
        tick.Tick+=(s,e)=>{
            if(initialized) Steam.SteamAPI_RunCallbacks();
            if(!done && helper!=null && helper.HasExited){Finish("ERROR","状态进程提前退出。");return;}
            if(age.Elapsed.TotalMinutes>=10){ Close(); return; }
            if(!done) next.Enabled=title.SelectedIndex>=0 && (phase==0||phaseClock.Elapsed.TotalSeconds>=15);
        };
        Present();tick.Start();
    }
    void Present(){
        profile.Visible=split.Visible=phase==0;extra.Visible=phase>0;extra.Checked=false;
        title.SelectedIndex=-1;answer.Clear();answer.Visible=phase>0;next.Enabled=false;
        info.Text=phase==0 ?
            "A   基线 · 尚未初始化 Steamworks\r\n请好友在桌面 Steam 好友列表查看你的游戏名称，然后在下面选择。\r\n若从资源管理器直接运行，请选「没有游戏名称」做对照。":
            (phase==1?"B   第一次发送":"C   更新状态")+"  ·  Steamworks AppID "+app+
            "\r\n请好友同时读出游戏名和下一行的英文单词与五位数字。\r\n选择实际游戏名，下方只填单词和数字（例如 TEST 12345），没有则留空。";
        note.Text=phase==0 ?
            "请选你已有许可的游戏。使用本机 Steam 测试所选游戏的状态模板。\r\n可能显示所选游戏并记录其时长。请先退出其他游戏，保持 Steam 在线。\r\n不接受请关闭窗口。无需扫码、密码或令牌。":
            "本地 API 已接受。等好友列表稳定后再提交（至少 15 秒）。\r\n请勿根据自己的 Steam 窗口作答。有多余文字请勾选。\r\n关闭窗口会尝试清空本次状态。";
        next.Text=phase==0?"同意并开始测试":phase==1?"记录并切换状态":"完成并保存报告";
        phaseClock.Restart();
    }
    void InitApi(){
        string tmp=Path.Combine(Path.GetTempPath(),"mc-probe-"+Guid.NewGuid().ToString("N"));
        string old=Environment.CurrentDirectory;
        Directory.CreateDirectory(tmp);
        try {
            // Isolate the development override. Never change the shortcut or any Steam file.
            File.WriteAllText(Path.Combine(tmp,"steam_appid.txt"),target.ToString(),Encoding.ASCII);
            Environment.CurrentDirectory=tmp;
            Environment.SetEnvironmentVariable("SteamAppId",target.ToString(),EnvironmentVariableTarget.Process);
            int result=Steam.SteamAPI_InitFlat(new byte[1024]);
            initialized=result==0;
        } finally {
            Environment.CurrentDirectory=old;
            File.Delete(Path.Combine(tmp,"steam_appid.txt"));
            Directory.Delete(tmp);
        }
        if(!initialized)throw new Exception("Steam 初始化失败。请保持 Steam 在线，检查所选游戏许可和运行权限。");
        IntPtr utils=Steam.SteamAPI_SteamUtils_v011();
        if(utils==IntPtr.Zero)throw new Exception("SteamUtils unavailable");
        app=Steam.SteamAPI_ISteamUtils_GetAppID(utils);
        if(app!=target)throw new Exception("实际 AppID 为 "+app+"，未发送状态。");
        friends=Steam.SteamAPI_SteamFriends_v018();
        if(friends==IntPtr.Zero)throw new Exception("SteamFriends unavailable");
    }
    void Configure(int index){
        target=targets[index];token=tokens[index];field=fields[index];
    }
    void StartSteam(){
        Configure(profile.SelectedIndex);
        separate=split.Checked;
        if(!separate){InitApi();return;}
        var pi=new ProcessStartInfo(Application.ExecutablePath,(offlineTest?"--test-pipe ":"--publisher ")+profile.SelectedIndex);
        pi.UseShellExecute=false;pi.RedirectStandardInput=true;pi.RedirectStandardOutput=true;
        pi.CreateNoWindow=true;
        // Keep the original shortcut context on the parent only.
        pi.EnvironmentVariables.Remove("SteamGameId");
        pi.EnvironmentVariables.Remove("SteamAppId");
        helper=Process.Start(pi);
        if(Reply()!="READY")throw new Exception("独立进程初始化失败，请检查游戏许可和 Steam 登录。");
        app=target;
    }
    string Reply(){
        var response=helper.StandardOutput.ReadLineAsync();
        if(!response.Wait(12000))throw new Exception("状态进程超时");
        return response.Result;
    }
    void Publish(string value,bool first){
        if(helper==null){
            Set(field,value);
            if(first)Set("steam_display",token);
            return;
        }
        helper.StandardInput.WriteLine(value);
        if(Reply()!="OK")throw new Exception("独立进程未能发布状态。");
    }
    static int Publisher(int index,bool test){
        using(var p=new Probe()){
            try {
                p.Configure(index);if(!test)p.InitApi();
                Console.WriteLine("READY");Console.Out.Flush();
                for(int n=1;n<=2;n++){
                    var line=Console.In.ReadLineAsync();
                    while(!line.Wait(100)){
                        if(!test)Steam.SteamAPI_RunCallbacks();
                        if(p.age.Elapsed.TotalMinutes>10)return 1;
                    }
                    string value=line.Result;
                    if(value==null)return 0;
                    if(!System.Text.RegularExpressions.Regex.IsMatch(value,n==1?"^MENU [0-9]{5}$":"^SURVIVAL [0-9]{5}$"))return 1;
                    if(!test){p.Publish(value,n==1);Steam.SteamAPI_RunCallbacks();}
                    Console.WriteLine("OK");Console.Out.Flush();
                }
                var stop=Console.In.ReadLineAsync();
                while(!stop.Wait(100)&&p.age.Elapsed.TotalMinutes<10)if(!test)Steam.SteamAPI_RunCallbacks();
                return 0;
            } catch {return 2;} finally {p.Stop();}
        }
    }
    void Set(string key,string value){
        if(!Steam.SteamAPI_ISteamFriends_SetRichPresence(friends,key,value))
            throw new Exception("Steam 拒绝了字段 "+key);
    }
    static string MakeCode(int n){
        byte[] bytes=new byte[4];
        using(var rng=RandomNumberGenerator.Create())rng.GetBytes(bytes);
        return (n==1?"MENU ":"SURVIVAL ")+(10000+BitConverter.ToUInt32(bytes,0)%90000);
    }
    static bool Match(string value,string actual){
        return value.Length>0&&String.Equals(value,actual.Trim(),StringComparison.OrdinalIgnoreCase);
    }
    static string Verdict(string[] t,bool[] m,bool[] a) {
        if(t[0]!="Minecraft")return "CONTROL_ONLY";
        if(!a[1]||!a[2])return "INCOMPLETE";
        if(!m[1]||!m[2])return "UPDATES_NOT_CONFIRMED";
        return t[1]=="Minecraft"&&t[2]=="Minecraft"?"BOTH_OBSERVED":"TITLE_CHANGED";
    }
    void Advance(){
        if(done){Close();return;}
        if(title.SelectedIndex<0)return;
        try{
            prefixes[phase]=extra.Checked;titles[phase]=title.Text;matched[phase]=Match(expected,answer.Text);
            if(phase==2){string verdict=Verdict(titles,matched,accepted);
                if(verdict=="BOTH_OBSERVED"&&(prefixes[1]||prefixes[2]))verdict="EXTRA_TEXT";
                Finish(verdict,"");return;}
            if(phase==0)StartSteam();
            phase++;
            expected=codes[phase]=MakeCode(phase);
            Publish(expected,phase==1);
            accepted[phase]=true;
            Present();
        }catch(Exception ex){Finish("ERROR",ex.Message);}
    }
    void Stop(){
        tick.Stop();
        if(helper!=null){
            try {helper.StandardInput.Close();helper.WaitForExit(2500);}catch{}
            helper.Dispose();helper=null;
        }
        if(initialized){
            if(friends!=IntPtr.Zero)Steam.SteamAPI_ISteamFriends_ClearRichPresence(friends);
            Steam.SteamAPI_RunCallbacks();Steam.SteamAPI_Shutdown();initialized=false;
        }
    }
    void Finish(string result,string error){
        done=true;Stop();split.Visible=profile.Visible=extra.Visible=false;title.Visible=false;answer.Visible=false;
        info.Text="结果   "+result+"\r\n"+error;
        string file="report-"+DateTime.Now.ToString("yyyyMMdd-HHmmss")+".json";
        var data=new{result,initialApp,gameId,app,target,separate,token,field,prefixes,titles,codes,matched,accepted,source="manual friend observation"};
        try{
            File.WriteAllText(Path.Combine(folder,file),new JavaScriptSerializer().Serialize(data));
            note.Text="报告已保存到程序目录\r\n"+file+"\r\n关闭程序后，请好友确认测试活动已经结束。";
        }catch(IOException){note.Text="报告写入失败，请截图保存本页。";}
        catch(UnauthorizedAccessException){note.Text="目录不可写，请截图保存本页。";}
        next.Text="退出";next.Enabled=true;
    }
    [STAThread]static int Main(string[] args){
        Application.EnableVisualStyles();
        int index;
        if(args.Length==2&&(args[0]=="--publisher"||args[0]=="--test-pipe")&&Console.IsInputRedirected&&Console.IsOutputRedirected&&int.TryParse(args[1],out index)&&index>=0&&index<targets.Length)return Publisher(index,args[0]=="--test-pipe");
        if(args.Length==1&&args[0]=="--self-test"){
            var t=new[]{"Minecraft","Minecraft","Minecraft"};
            var m=new[]{false,true,true};var a=new[]{false,true,true};
            if(Verdict(t,m,a)!="BOTH_OBSERVED"||Match("MENU 12345","SURVIVAL 12345"))return 1;
            t[2]="Counter-Strike 2";if(Verdict(t,m,a)!="TITLE_CHANGED")return 2;
            m[2]=false;if(Verdict(t,m,a)!="UPDATES_NOT_CONFIRMED")return 3;
            t[0]="没有游戏名称";if(Verdict(t,m,a)!="CONTROL_ONLY")return 4;
            using(var p=new Probe()){if(p.next.Enabled||p.title.Items.Count!=6||p.profile.Items.Count!=3||!p.split.Checked)return 5;
                p.offlineTest=true;p.StartSteam();p.Publish("MENU 18315",true);p.Publish("SURVIVAL 78677",false);p.Stop();
            }
            return 0;
        }
        Application.Run(new Probe());return 0;
    }
}
