param($Fichier, $Sortie)
Add-Type @"
using System; using System.Text; using System.Runtime.InteropServices;
public static class Rm {
  [StructLayout(LayoutKind.Sequential)] public struct P { public int Id; public System.Runtime.InteropServices.ComTypes.FILETIME T; }
  [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] public struct I { public P Pr; [MarshalAs(UnmanagedType.ByValTStr,SizeConst=256)] public string Nom; [MarshalAs(UnmanagedType.ByValTStr,SizeConst=64)] public string Service; public int Type; public uint Etat; public uint Session; [MarshalAs(UnmanagedType.Bool)] public bool R; }
  [DllImport("rstrtmgr.dll",CharSet=CharSet.Unicode)] public static extern int RmStartSession(out uint h,int f,StringBuilder k);
  [DllImport("rstrtmgr.dll",CharSet=CharSet.Unicode)] public static extern int RmRegisterResources(uint h,uint n,string[] f,uint a,IntPtr b,uint c,string[] d);
  [DllImport("rstrtmgr.dll")] public static extern int RmGetList(uint h,out uint need,ref uint n,[In,Out] I[] l,ref uint raison);
  public static string Lire(string f){ uint h; RmStartSession(out h,0,new StringBuilder(64)); RmRegisterResources(h,1,new[]{f},0,IntPtr.Zero,0,null); uint need,n=10,r=0; var l=new I[10]; int c=RmGetList(h,out need,ref n,l,ref r); var s="code "+c+", raison "+r+", processus "+n; for(int i=0;i<n;i++) s+=" ["+l[i].Pr.Id+" "+l[i].Nom+" type "+l[i].Type+"]"; return s; }
}
"@
[Rm]::Lire($Fichier) | Out-File $Sortie -Encoding utf8
