$ErrorActionPreference = 'Stop'
# Ask the actual desktop Shell view, not an in-process Shell.Application,
# to execute the worker. See Microsoft's "Execute in Explorer" sample.
Add-Type -ReferencedAssemblies 'Microsoft.CSharp.dll','System.Core.dll' -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class DesktopLaunch {
    public static void Execute(string file, string args, string directory) {
        object shell = null, windows = null, desktop = null, view = null, application = null;
        try {
            shell = Activator.CreateInstance(Type.GetTypeFromProgID("Shell.Application"));
            windows = ((dynamic)shell).Windows();
            object location = 0, root = null;
            int handle;
            desktop = ((dynamic)windows).FindWindowSW(ref location, ref root, 8, out handle, 1);
            if (desktop == null || handle == 0) throw new InvalidOperationException("Explorer desktop unavailable.");
            view = ((dynamic)desktop).Document;
            application = ((dynamic)view).Application;
            ((dynamic)application).ShellExecute(file, args, directory, "open", 1);
        } finally {
            foreach (object item in new [] { application, view, desktop, windows, shell }) {
                if (item != null && Marshal.IsComObject(item)) Marshal.ReleaseComObject(item);
            }
        }
    }
}
'@
[DesktopLaunch]::Execute($env:HMCL_STEAM_HANDOFF_EXE, $env:HMCL_STEAM_HANDOFF_ARGS, $env:HMCL_STEAM_HANDOFF_DIR)
