# Compiles crates/engine/assets/shaders/pointer.hlsl with Windows' own compiler (d3dcompiler_47.dll):
# run on Windows after changing it, and commit what it writes beside it.
$dir = Join-Path $PSScriptRoot '..\crates\engine\assets\shaders'
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class Hlsl {
  [ComImport, Guid("8BA5FB08-5195-40e2-AC58-0D989C3A0102"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IBlob { [PreserveSig] IntPtr GetBufferPointer(); [PreserveSig] UIntPtr GetBufferSize(); }
  [DllImport("d3dcompiler_47.dll")] static extern int D3DCompile(byte[] src, UIntPtr n, string name, IntPtr defs, IntPtr inc, string entry, string target, uint f1, uint f2, out IBlob code, out IBlob err);
  static byte[] Bytes(IBlob b) { var o = new byte[(int)b.GetBufferSize().ToUInt32()]; Marshal.Copy(b.GetBufferPointer(), o, 0, o.Length); return o; }
  public static byte[] Make(string src, string entry, string target) {
    var s = Encoding.ASCII.GetBytes(src); IBlob code, err;
    int hr = D3DCompile(s, (UIntPtr)s.Length, "pointer.hlsl", IntPtr.Zero, IntPtr.Zero, entry, target, 1u << 15, 0, out code, out err);
    if (hr < 0) throw new Exception(err == null ? hr.ToString("x") : Encoding.ASCII.GetString(Bytes(err)));
    return Bytes(code);
  }
}
'@
$src = [IO.File]::ReadAllText((Join-Path $dir 'pointer.hlsl'))
foreach ($x in @('corner', 'vs_4_0', 'pointer.vs.dxbc'), @('color', 'ps_4_0', 'pointer.ps.dxbc')) {
  $b = [Hlsl]::Make($src, $x[0], $x[1]); [IO.File]::WriteAllBytes((Join-Path $dir $x[2]), $b); "$($x[2]): $($b.Length) bytes"
}
