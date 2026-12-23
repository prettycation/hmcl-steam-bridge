$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
Add-Type -AssemblyName System.Drawing
$grid = $env:HMCL_STEAM_GRID
$id = $env:HMCL_STEAM_APPID
$catalog = 'https://displaycatalog.mp.microsoft.com/v7.0/products?bigIds=9NXP44L49SHJ&market=US&languages=en-us'
$images = $null
function Save-Art($stem, $kinds) {
    foreach ($ext in 'jpg','png','jpeg','webp','gif') {
        if (Test-Path -LiteralPath (Join-Path $grid "$stem.$ext")) { return }
    }
    if (!$script:images) {
        $response = Invoke-RestMethod -Uri $catalog -TimeoutSec 12
        $script:images = $response.Products[0].LocalizedProperties[0].Images
    }
    foreach ($kind in $kinds) {
        $item = $script:images | Where-Object ImagePurpose -eq $kind | Select-Object -First 1
        if (!$item) { continue }
        $url = $item.Uri -replace '^//','https://'
        if ($url -notmatch '^https://(store-images\.s-microsoft\.com|store-images\.microsoft\.com)/') { continue }
        $tmp = Join-Path $grid ([guid]::NewGuid().ToString())
        try {
            Invoke-WebRequest -UseBasicParsing -Uri $url -TimeoutSec 15 -OutFile $tmp
            $img = [Drawing.Image]::FromFile($tmp)
            try {
                if ($img.Width -lt 100 -or $img.Height -lt 100) { throw 'Invalid image dimensions' }
                if ($img.RawFormat.Guid -eq [Drawing.Imaging.ImageFormat]::Png.Guid) { $ext = 'png' }
                elseif ($img.RawFormat.Guid -eq [Drawing.Imaging.ImageFormat]::Jpeg.Guid) { $ext = 'jpg' }
                else { throw 'Unsupported cover format' }
            } finally { $img.Dispose() }
            [IO.File]::Move($tmp, (Join-Path $grid "$stem.$ext"))
            Write-Output "Saved $stem.$ext ($kind)"
            return
        } finally { if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp -Force } }
    }
    throw "Missing catalog artwork for $stem"
}
function Save-Icon {
    $dest = Join-Path $grid ($id + '_icon.ico')
    if (Test-Path -LiteralPath $dest) { return }
    $stem = $id + '_icon_source'
    $source = $null
    try {
        try {
            Save-Art $stem @('Tile','Logo','BrandedKeyArt','Poster')
            $source = Get-ChildItem -LiteralPath $grid -File | Where-Object BaseName -eq $stem | Select-Object -First 1
        } catch {
            # Existing downloaded grid art can still provide a usable icon offline.
            $source = Get-ChildItem -LiteralPath $grid -File | Where-Object { $_.BaseName -in @($id,($id+'p'),($id+'_hero')) -and $_.Extension -in @('.png','.jpg','.jpeg') } | Select-Object -First 1
        }
        if (!$source) { throw 'No Minecraft icon source available' }
        $img = [Drawing.Image]::FromFile($source.FullName)
        try {
            $bitmap = New-Object Drawing.Bitmap 64,64
            try {
                $g = [Drawing.Graphics]::FromImage($bitmap)
                try {
                    $g.Clear([Drawing.Color]::Transparent)
                    $g.InterpolationMode = [Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
                    $scale = [Math]::Min(64.0/$img.Width,64.0/$img.Height)
                    $w = [int]($img.Width*$scale); $h = [int]($img.Height*$scale)
                    $g.DrawImage($img,[int]((64-$w)/2),[int]((64-$h)/2),$w,$h)
                } finally { $g.Dispose() }
                $png = New-Object IO.MemoryStream
                try { $bitmap.Save($png,[Drawing.Imaging.ImageFormat]::Png); $payload = $png.ToArray() }
                finally { $png.Dispose() }
            } finally { $bitmap.Dispose() }
        } finally { $img.Dispose() }
        $tmp = Join-Path $grid ([guid]::NewGuid().ToString())
        try {
            $stream = [IO.File]::Create($tmp)
            $writer = New-Object IO.BinaryWriter $stream
            try {
                $writer.Write([uint16]0); $writer.Write([uint16]1); $writer.Write([uint16]1)
                $writer.Write([byte]64); $writer.Write([byte]64); $writer.Write([byte]0); $writer.Write([byte]0)
                $writer.Write([uint16]1); $writer.Write([uint16]32); $writer.Write([uint32]$payload.Length); $writer.Write([uint32]22)
                $writer.Write([byte[]]$payload)
            } finally { $writer.Dispose(); $stream.Dispose() }
            [IO.File]::Move($tmp,$dest)
        } finally { if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp -Force } }
        Write-Output 'Saved shortcut icon'
    } finally {
        if ($source -and $source.BaseName -eq $stem) { Remove-Item -LiteralPath $source.FullName -Force }
    }
}
try { Save-Icon } catch { Write-Warning $_.Exception.Message }
Save-Art ($id + 'p') @('Poster','BoxArt','BrandedKeyArt','Tile')
Save-Art $id @('TitledHeroArt','SuperHeroArt','FeaturePromotionalSquareArt','Screenshot')
Save-Art ($id + '_hero') @('SuperHeroArt','Screenshot','TitledHeroArt')
