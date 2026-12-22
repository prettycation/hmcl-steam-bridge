using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.IO.Pipes;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using Microsoft.Win32;
using Iced.Intel;

// Windows x64 only. All interfaces belong to the Steam library loaded by this
// disposable publisher. The desktop Steam process is never opened or modified.
sealed class GameMod : IDisposable {
    public const uint App = 1085660;
    // "MCST" little endian, with the high bit set. Type 1 = k_EGameIDTypeGameMod.
    public const ulong Id = (0xd453434dUL << 32) | (1UL << 24) | App;
    public const string Token = "#RichStatus";
    public string Stage = "startup", Actual = "unknown", ActualApp = "unknown";
    public int Engine;
    public bool SpawnReply;
    IntPtr module, friends;
    int pipe,user;
    bool sent;
    NamedPipeServerStream channel;
    ReleaseUser releaseUser;
    ReleasePipe releasePipe;
    Put put;
    Clear clear;

    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern IntPtr LoadLibraryEx(string path,IntPtr reserved,uint flags);
    [DllImport("kernel32.dll", CharSet=CharSet.Ansi,ExactSpelling=true)]
    static extern IntPtr GetProcAddress(IntPtr h,string name);

    delegate IntPtr Factory(string name,IntPtr error);
    delegate int Create();
    delegate int Connect(int p);
    delegate void ReleaseUser(int pipe,int user);
    delegate void ReleasePipe(int pipe);
    delegate IntPtr GetInterface(IntPtr self,int u,int p);
    delegate IntPtr GetUtils(IntPtr self,int p);
    [return:MarshalAs(UnmanagedType.I1)] delegate bool Owned(IntPtr self,uint app);
    delegate uint SetApp(IntPtr self,uint app,[MarshalAs(UnmanagedType.I1)]bool track);
    [return:MarshalAs(UnmanagedType.I1)] delegate bool Spawn(IntPtr self,byte[] path,byte[] command,
        byte[] directory,ref ulong game,byte[] title,ulong a,ulong b,ulong c);
    [return:MarshalAs(UnmanagedType.I1)] delegate bool Put(IntPtr self,uint app,string key,string value);
    delegate void Clear(IntPtr self,uint app);

    static T Bind<T>(IntPtr address) where T:class {
        if(address==IntPtr.Zero)throw new InvalidOperationException("Missing "+typeof(T).Name);
        return (T)(object)Marshal.GetDelegateForFunctionPointer(address,typeof(T));
    }
    T Export<T>(string name) where T:class { return Bind<T>(GetProcAddress(module,name)); }

    [StructLayout(LayoutKind.Sequential)]
    struct Region {
        public IntPtr Base,Allocation;
        public uint AllocationProtection;
        public UIntPtr Size;
        public uint State,Protection,Type;
    }
    [DllImport("kernel32.dll")]
    static extern UIntPtr VirtualQuery(IntPtr address,out Region data,UIntPtr count);
    // Reject pointers outside this local DLL and reads across region boundaries.
    bool Contains(IntPtr p,int size,bool code) {
        Region r;
        if(p==IntPtr.Zero||VirtualQuery(p,out r,(UIntPtr)48)==UIntPtr.Zero||
           r.Allocation!=module||r.State!=0x1000||(r.Protection&0x100)!=0)return false;
        uint protection=r.Protection&255;
        if(code ? protection!=0x20 : protection!=2 && protection!=4)return false;
        return (ulong)(p.ToInt64()-r.Base.ToInt64()+size)<=r.Size.ToUInt64();
    }
    IntPtr Slot(IntPtr obj,int index) {
        if(obj==IntPtr.Zero)return IntPtr.Zero;
        IntPtr entry=IntPtr.Add(Marshal.ReadIntPtr(obj),index*8);
        if(!Contains(entry,8,false))return IntPtr.Zero;
        IntPtr fn=Marshal.ReadIntPtr(entry);
        return Contains(fn,256,true)?fn:IntPtr.Zero;
    }
    // BOIII's name-based client interface approach. Limit resolution to the
    // requested method names and a bounded, read-only prefix of each stub.
    Dictionary<string,IntPtr> Methods(IntPtr obj,params string[] names) {
        var found=new Dictionary<string,IntPtr>();
        var buf=new byte[256];
        for(int i=0;i<384 && found.Count<names.Length;i++){
            IntPtr fn=Slot(obj,i);
            if(fn==IntPtr.Zero)break;
            Marshal.Copy(fn,buf,0,buf.Length);
            var decoder=Iced.Intel.Decoder.Create(64,buf,(ulong)fn.ToInt64(),DecoderOptions.None);
            for(int j=0;j<80;j++){
                Instruction op;decoder.Decode(out op);
                if(op.Code==Code.INVALID||op.Mnemonic==Mnemonic.Ret||op.Mnemonic==Mnemonic.Int3)break;
                if(op.Mnemonic!=Mnemonic.Lea||!op.IsIPRelativeMemoryOperand)continue;
                IntPtr str=new IntPtr((long)op.IPRelativeMemoryAddress);
                foreach(string name in names){
                    if(!Contains(str,name.Length+1,false)||Marshal.ReadByte(str,name.Length)!=0)continue;
                    if(Marshal.PtrToStringAnsi(str,name.Length)==name)found[name]=fn;
                }
            }
        }
        foreach(string name in names)if(!found.ContainsKey(name)){
            Stage="missing_"+name;
            throw new NotSupportedException();
        }
        return found;
    }
    void ConnectLocal(){
        Stage="local_steam";
        string dll=Registry.GetValue(@"HKEY_CURRENT_USER\Software\Valve\Steam\ActiveProcess","SteamClientDll64",null) as string;
        if(String.IsNullOrEmpty(dll)){
            string dir=Registry.GetValue(@"HKEY_CURRENT_USER\Software\Valve\Steam","SteamPath",null) as string;
            dll=Path.Combine(dir??"","steamclient64.dll");
        }
        if(!Path.IsPathRooted(dll)||dll.StartsWith(@"\\")||!File.Exists(dll)||
            !String.Equals(Path.GetFileName(dll),"steamclient64.dll",StringComparison.OrdinalIgnoreCase))throw new FileNotFoundException();
        Stage="load_client";
        module=LoadLibraryEx(Path.GetFullPath(dll),IntPtr.Zero,0x100|0x800);
        if(module==IntPtr.Zero)throw new InvalidOperationException();
        Stage="client_engine";
        var make=Export<Factory>("CreateInterface");
        IntPtr engine=IntPtr.Zero;
        for(int i=1;i<=999;i++){
            engine=make("CLIENTENGINE_INTERFACE_VERSION"+i.ToString("000"),IntPtr.Zero);
            if(engine!=IntPtr.Zero){Engine=i;break;}
        }
        if(engine==IntPtr.Zero)throw new NotSupportedException();
        Stage="local_session";
        releaseUser=Export<ReleaseUser>("Steam_ReleaseUser");
        releasePipe=Export<ReleasePipe>("Steam_BReleaseSteamPipe");
        pipe=Export<Create>("Steam_CreateSteamPipe")();
        if(pipe<=0)throw new InvalidOperationException();
        user=Export<Connect>("Steam_ConnectToGlobalUser")(pipe);
        if(user<=0)throw new InvalidOperationException();
        Stage="interfaces";
        var u=Bind<GetInterface>(Slot(engine,8))(engine,user,pipe);
        friends=Bind<GetInterface>(Slot(engine,13))(engine,user,pipe);
        var utils=Bind<GetUtils>(Slot(engine,14))(engine,pipe);
        var um=Methods(u,"BIsSubscribedApp","SpawnProcess");
        var fm=Methods(friends,"SetRichPresence","ClearRichPresence");
        var util=Methods(utils,"SetAppIDForCurrentPipe");
        Stage="license";
        if(!Bind<Owned>(um["BIsSubscribedApp"])(u,App))throw new InvalidOperationException();
        put=Bind<Put>(fm["SetRichPresence"]);clear=Bind<Clear>(fm["ClearRichPresence"]);
        Stage="app_context";
        Bind<SetApp>(util["SetAppIDForCurrentPipe"])(utils,App,false);
        StartMarker(u,Bind<Spawn>(um["SpawnProcess"]));
    }

    static byte[] Utf(string s){return Encoding.UTF8.GetBytes(s+"\0");}
    void StartMarker(IntPtr u,Spawn spawn){
        Stage="marker_channel";
        string key=Guid.NewGuid().ToString("N");
        channel=new NamedPipeServerStream("MCSteam-"+key,PipeDirection.InOut,1,PipeTransmissionMode.Byte,PipeOptions.Asynchronous);
        var pending=channel.BeginWaitForConnection(null,null);
        string exe=System.Windows.Forms.Application.ExecutablePath;
        string arg="--marker "+key;
        ulong game=Id;
        Stage="spawn";
        if(spawn==null){
            Process.Start(new ProcessStartInfo(exe,arg){UseShellExecute=false}).Dispose();
            SpawnReply=true;
        }else{
            SpawnReply=spawn(u,Utf(exe),Utf("\""+exe+"\" "+arg),Utf(Path.GetDirectoryName(exe)),
                ref game,Utf("Minecraft"),0,0,0);
        }
        Stage=SpawnReply?"marker_timeout":"spawn_declined";
        if(!pending.AsyncWaitHandle.WaitOne(12000))throw new TimeoutException();
        channel.EndWaitForConnection(pending);
        Stage="marker_reply";
        var read=new StreamReader(channel).ReadLineAsync();
        if(!read.Wait(3000)||read.Result==null)throw new IOException();
        var parts=read.Result.Split('|');
        ulong parsed;
        if(parts.Length!=2)throw new IOException();
        if(ulong.TryParse(parts[0],out parsed))Actual=parsed.ToString();
        if(ulong.TryParse(parts[1],out parsed))ActualApp=parsed.ToString();
        Stage="ready";
    }
    public static int Marker(string key){
        Guid id;
        if(!Guid.TryParseExact(key,"N",out id))return 1;
        try{
            using(var ch=new NamedPipeClientStream(".","MCSteam-"+key,PipeDirection.InOut,PipeOptions.Asynchronous)){
                ch.Connect(5000);
                var w=new StreamWriter(ch,new UTF8Encoding(false));
                w.WriteLine((Environment.GetEnvironmentVariable("SteamGameId")??"")+"|"+
                    (Environment.GetEnvironmentVariable("SteamAppId")??""));w.Flush();
                ch.ReadAsync(new byte[1],0,1).Wait(610000);
            }
            return 0;
        }catch{return 2;}
    }
    public void Start(bool offline){
        if(offline)StartMarker(IntPtr.Zero,null);
        else ConnectLocal();
    }
    public void Send(string code){
        if(channel==null||!channel.IsConnected)throw new IOException();
        Stage="set_status";
        if(!put(friends,App,"status",code))throw new InvalidOperationException();
        sent=true;
        Stage="set_template";
        if(!put(friends,App,"steam_display",Token))throw new InvalidOperationException();
        Stage="ready";
    }
    public string Details(){
        return Stage+"|"+Actual+"|"+ActualApp+"|"+Engine+"|"+SpawnReply;
    }
    public void Dispose(){
        if(sent)clear(friends,App);
        if(channel!=null)channel.Dispose();
        if(user>0)releaseUser(pipe,user);
        if(pipe>0)releasePipe(pipe);
    }
}