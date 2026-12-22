using System;
using System.IO;
using System.Drawing;
using System.Diagnostics;
using System.Windows.Forms;
using System.Security.Cryptography;
using System.Web.Script.Serialization;

sealed class Probe : Form {
    readonly Label info=new Label(),note=new Label();
    readonly ComboBox title=new ComboBox();
    readonly TextBox answer=new TextBox();
    readonly CheckBox extra=new CheckBox();
    readonly Button next=new Button();
    readonly Timer tick=new Timer{Interval=250};
    readonly Stopwatch age=Stopwatch.StartNew(),elapsed=new Stopwatch();
    readonly string[] titles=new string[3],codes=new string[3];
    readonly bool[] matched=new bool[3],accepted=new bool[3],prefixes=new bool[3];
    string stage="start",markerGameId="unknown",markerAppId="unknown",engine="",spawnReply="not_called",clientVersion="",scanStop="";
    int methodsRead,limitedMethods,lateNames;
    int phase=-1;
    bool done,busy;
    Process worker;

    Probe(){
        Text="Minecraft  |  GameMod · 3.1";
        Font=new Font("Microsoft YaHei UI",10);
        AutoScaleMode=AutoScaleMode.Dpi;ClientSize=new Size(610,435);
        FormBorderStyle=FormBorderStyle.FixedDialog;MaximizeBox=false;
        StartPosition=FormStartPosition.CenterScreen;
        info.SetBounds(24,18,560,105);
        title.SetBounds(24,125,560,32);title.DropDownStyle=ComboBoxStyle.DropDownList;
        title.Items.AddRange(new object[]{"Minecraft","Destiny 2","其他游戏名称","没有游戏名称"});
        answer.SetBounds(24,165,560,32);
        extra.SetBounds(24,201,560,30);extra.Text="状态行还有其他文字（游戏名以外的前后缀）";
        note.SetBounds(24,245,560,115);next.SetBounds(24,370,560,44);
        Controls.AddRange(new Control[]{info,title,answer,extra,note,next});
        next.Click+=(s,e)=>Advance();
        FormClosed+=(s,e)=>Stop();
        tick.Tick+=(s,e)=>{
            if(done||busy)return;
            if(worker!=null&&worker.HasExited){Finish("ERROR","发布进程已退出，退出码 "+worker.ExitCode);return;}
            if(age.Elapsed.TotalMinutes>10){Finish("TIMEOUT","已超时");return;}
            next.Enabled=phase<0||(title.SelectedIndex>=0&&elapsed.Elapsed.TotalSeconds>=15);
        };
        Present();tick.Start();
    }
    void Present(){
        title.Visible=phase>=0;title.SelectedIndex=-1;
        extra.Visible=answer.Visible=phase>0;extra.Checked=false;answer.Clear();
        next.Enabled=phase<0;
        if(phase<0){
            info.Text="先保持 Steam 在线并退出其他游戏。请好友展开桌面 Steam 好友列表。\r\n本机将请求 Minecraft 模组身份，使用 Destiny 2 的纯文本模板。\r\n启动后请等候 15 秒以上，再让好友读出实际显示内容。";
            note.Text="实验性客户端接口可能不兼容。需已有 Destiny 2 许可。\r\n可能显示 Destiny 2 或记录其游戏时长。不会启动实际游戏。\r\n本程序只在发送端运行，无需扫码。不同意请关闭。";
            next.Text="同意并请求 GameMod 启动";return;
        }
        info.Text=phase==0?
            "A   已收到 Steam 启动的子进程回报，尚未发送状态。\r\n让好友读出游戏名，在下面选择实际显示的名称。\r\n即使标题没有保留，也可继续测试第二行。":
            (phase==1?"B   第一次发送":"C   更新状态")+
            "\r\n让好友同时读出游戏名和状态行。选择标题，输入单词及五位数字。\r\n例如 TEST 12345。没有状态请留空。额外文字请勾选。";
        note.Text="子进程 SteamGameId   "+markerGameId+"\r\n请求的 GameMod ID   "+GameMod.Id+
            "\r\n请以好友实际看到的文字为准。等显示稳定后再提交。";
        next.Text=phase==0?"记录并发送第一条状态":phase==1?"记录并更新状态":"完成并保存报告";
        elapsed.Restart();
    }
    string Reply(){
        var wait=Stopwatch.StartNew();
        while(wait.ElapsedMilliseconds<25000){
            var task=worker.StandardOutput.ReadLineAsync();
            if(!task.Wait(Math.Max(1,25000-(int)wait.ElapsedMilliseconds)))break;
            if(task.Result==null)throw new Exception("发布进程意外退出。");
            if(!task.Result.StartsWith("MC3|"))continue;
            string[] fields=task.Result.Split('|');
            if(fields.Length!=11)throw new IOException();
            stage=fields[1];markerGameId=fields[2];markerAppId=fields[3];engine=fields[4];spawnReply=fields[5];
            clientVersion=fields[6];methodsRead=int.Parse(fields[7]);scanStop=fields[8];
            limitedMethods=int.Parse(fields[9]);lateNames=int.Parse(fields[10]);
            if(stage!="ready")throw new Exception("接口或许可检查失败，请保留报告。");
            return stage;
        }
        throw new TimeoutException("未收到发布进程回报。");
    }
    void StartWorker(bool test){
        var pi=new ProcessStartInfo(Application.ExecutablePath,test?"--test-pipe":"--publisher");
        pi.UseShellExecute=false;pi.RedirectStandardInput=true;pi.RedirectStandardOutput=true;
        pi.CreateNoWindow=true;
        pi.EnvironmentVariables.Remove("SteamGameId");pi.EnvironmentVariables.Remove("SteamAppId");
        stage="start_publisher";worker=Process.Start(pi);Reply();
    }
    void Publish(string value){
        stage="send";worker.StandardInput.WriteLine(value);Reply();
    }
    static void Report(GameMod mod){Console.WriteLine("MC3|"+mod.Details());Console.Out.Flush();}
    static int Publisher(bool test){
        using(var mod=new GameMod()){
            try{
                mod.Start(test);Report(mod);
                for(int n=1;n<=2;n++){
                    string line=Console.ReadLine();
                    if(line==null)return 0;
                    if(!System.Text.RegularExpressions.Regex.IsMatch(line,n==1?"^MENU [0-9]{5}$":"^SURVIVAL [0-9]{5}$"))return 1;
                    if(!test)mod.Send(line);
                    Report(mod);
                }
                Console.ReadLine();return 0;
            }catch{Report(mod);return 2;}
        }
    }
    static string MakeCode(int n){
        byte[] bytes=new byte[4];
        using(var rng=RandomNumberGenerator.Create())rng.GetBytes(bytes);
        return (n==1?"MENU ":"SURVIVAL ")+(10000+BitConverter.ToUInt32(bytes,0)%90000);
    }
    string Verdict(){
        if(!accepted[1]||!accepted[2])return "INCOMPLETE";
        if(!matched[1]||!matched[2])return "UPDATES_NOT_CONFIRMED";
        if(titles[1]!="Minecraft"||titles[2]!="Minecraft")return "TITLE_CHANGED";
        if(prefixes[1]||prefixes[2])return "EXTRA_TEXT";
        return titles[0]=="Minecraft"?"BOTH_OBSERVED":"BOTH_AFTER_UPDATE";
    }
    void Advance(){
        if(done){Close();return;}
        if(busy||(phase>=0&&title.SelectedIndex<0))return;
        busy=true;next.Enabled=false;
        try{
            if(phase<0){
                next.Text="正在等待 Steam 启动模组进程…";next.Refresh();
                StartWorker(false);phase=0;Present();return;
            }
            prefixes[phase]=extra.Checked;titles[phase]=title.Text;
            if(phase>0)matched[phase]=String.Equals(codes[phase],answer.Text.Trim(),StringComparison.OrdinalIgnoreCase);
            if(phase==2){Finish(Verdict(),"");return;}
            phase++;codes[phase]=MakeCode(phase);Publish(codes[phase]);
            accepted[phase]=true;Present();
        }catch(Exception ex){Finish("ERROR",ex.Message);}
        finally{busy=false;}
    }
    void Stop(){
        tick.Stop();
        if(worker!=null){
            try{worker.StandardInput.Close();worker.WaitForExit(3000);}catch{}
            worker.Dispose();worker=null;
        }
    }
    void Finish(string result,string error){
        done=true;Stop();title.Visible=extra.Visible=answer.Visible=false;
        info.Text="结果   "+result+"\r\n阶段   "+stage+"\r\n"+error;
        string file="report-v3.1-"+DateTime.Now.ToString("yyyyMMdd-HHmmss")+".json";
        var data=new{result,stage,requestedGameId=GameMod.Id.ToString(),markerGameId,markerAppId,
            idMatches=markerGameId==GameMod.Id.ToString(),engine,spawnReply,clientVersion,methodsRead,scanStop,limitedMethods,lateNames,target=GameMod.App,
            token=GameMod.Token,field="status",titles,codes,matched,accepted,prefixes,source="manual friend observation"};
        try{
            File.WriteAllText(Path.Combine(AppDomain.CurrentDomain.BaseDirectory,file),new JavaScriptSerializer().Serialize(data));
            note.Text="报告已保存到程序目录\r\n"+file+"\r\n请好友确认测试活动已结束。";
        }catch{note.Text="报告写入失败，请截图保存本页。";}
        next.Text="退出";next.Enabled=true;
    }
    [STAThread]static int Main(string[] args){
        if(args.Length==2&&args[0]=="--marker")return GameMod.Marker(args[1]);
        if(args.Length==1&&(args[0]=="--publisher"||args[0]=="--test-pipe")&&Console.IsInputRedirected&&Console.IsOutputRedirected)
            return Publisher(args[0]=="--test-pipe");
        Application.EnableVisualStyles();
        if(args.Length==1&&args[0]=="--self-test"){
            if(!GameMod.CheckReader()||GameMod.Id!=15299646357117112540UL||GameMod.Token!="#RichStatus")return 1;
            using(var p=new Probe()){
                try{
                    p.StartWorker(true);p.Publish("MENU 18315");p.Publish("SURVIVAL 78677");
                    p.titles[0]=p.titles[1]=p.titles[2]="Minecraft";
                    p.matched[1]=p.matched[2]=p.accepted[1]=p.accepted[2]=true;
                    if(p.Verdict()!="BOTH_OBSERVED")return 2;
                    p.titles[2]="Destiny 2";if(p.Verdict()!="TITLE_CHANGED")return 3;
                    p.matched[2]=false;if(p.Verdict()!="UPDATES_NOT_CONFIRMED")return 4;
                }catch{return 5;}finally{p.Stop();}
            }
            return 0;
        }
        Application.Run(new Probe());return 0;
    }
}