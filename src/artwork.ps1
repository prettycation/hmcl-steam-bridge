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
Save-Art ($id + 'p') @('Poster','BoxArt','BrandedKeyArt','Tile')
Save-Art $id @('TitledHeroArt','SuperHeroArt','FeaturePromotionalSquareArt','Screenshot')
Save-Art ($id + '_hero') @('SuperHeroArt','Screenshot','TitledHeroArt')
