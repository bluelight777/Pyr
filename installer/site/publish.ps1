# Upload this Pyr release to pyr.gg (your Hostinger VPS).
# Run publish.cmd. It asks for the VPS root password twice (once to upload, once to install).
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$server = "root@2.24.121.231"
Write-Host "Uploading Pyr to pyr.gg..."
Write-Host "Type your VPS root password when asked (the letters don't show while you type)."
Write-Host "If it asks 'Are you sure you want to continue connecting', type yes."
# Into a new folder with a random name in root's own home folder (not /tmp, where another
# account on the VPS could put its own files in the way before they run as root).
$folder = "pyr-release-" + [guid]::NewGuid().ToString("N").Substring(0, 16)
# Big files can arrive in parts (name.part1, name.part2, ...), anywhere in the upload (the
# downloads, the Library): put each back together, and check the downloads against latest2.json.
# (0.16.26: the copies under the names that never change are made on the VPS, by install-site.sh.
# They went up from here before, over half of all there was to upload.)
$site = Join-Path $here "upload\pyr"
foreach ($first in @(Get-ChildItem -Path (Join-Path $here "upload") -Recurse -Filter "*.part1")) {
    $whole = Join-Path $first.DirectoryName ($first.Name -replace '\.part1$', '')
    $out = [System.IO.File]::Create($whole)
    try {
        $i = 1
        while (Test-Path "$whole.part$i") {
            $bytes = [System.IO.File]::ReadAllBytes("$whole.part$i")
            $out.Write($bytes, 0, $bytes.Length)
            $i++
        }
    } finally {
        $out.Close()
    }
    Get-ChildItem -Path $first.DirectoryName -Filter "$(Split-Path -Leaf $whole).part*" | Remove-Item
}
$manifest = (Get-Content -Raw (Join-Path $site "latest2.json") | ConvertFrom-Json).manifest | ConvertFrom-Json
# (The downloads, and the lists of the files by themselves, for the updates that bring only what changed.)
$downloads = @($manifest.windows, $manifest.linux_deb, $manifest.linux)
if ($null -ne $manifest.parts) { $downloads += @($manifest.parts.windows, $manifest.parts.linux) }
foreach ($d in $downloads) {
    if ($null -eq $d) { continue }
    $file = Join-Path $site (([uri]$d.url).AbsolutePath.TrimStart('/') -replace '/', '\')
    if (-not (Test-Path $file)) { throw "$file is missing." }
    if ((Get-FileHash -Algorithm SHA256 $file).Hash.ToLower() -ne $d.sha256) {
        throw "$file isn't the file latest2.json describes (a part missing or damaged?)."
    }
}
scp -r "$here\upload" "${server}:$folder"
if ($LASTEXITCODE -ne 0) {
    # What arrived of it would stay on the VPS's disk for good. (How much that is isn't known here: nothing at all, where the password was wrong.)
    Write-Host "The upload didn't go through. Whatever arrived of it is taken off the VPS again now (your password once more):"
    ssh $server "rm -rf ~/$folder"
    throw "The upload didn't work. Nothing on pyr.gg changed: publish.cmd can be run again."
}
ssh $server "bash ~/$folder/install-site.sh"
if ($LASTEXITCODE -ne 0) { throw "Putting the files on the website didn't work." }
$f = Invoke-RestMethod -Uri "https://pyr.gg/latest2.json" -Headers @{ "Cache-Control" = "no-cache" }
$m = $f.manifest | ConvertFrom-Json
Write-Host ""
Write-Host "Done: pyr.gg now offers Pyr $($m.version). Running copies offer the update by themselves, most of them at once and the rest within ten minutes (0.16.24 and older within a few hours, or right away when reopened); copies of 0.13.28 and older are told by the server to get it from pyr.gg."
