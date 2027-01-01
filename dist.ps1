$ErrorActionPreference = 'Stop'
$name = '1500px-export 产品图导出插件.exe'
$dist = Join-Path $PSScriptRoot 'dist'
$destination = Join-Path $dist $name

Push-Location -LiteralPath $PSScriptRoot
try {
    # Use the executable reported by this build, including custom Cargo target directories.
    $artifact = cargo build --locked --release --bin 1500px-export --message-format=json-render-diagnostics |
        ForEach-Object { $_ | ConvertFrom-Json } |
        Where-Object { $_.reason -eq 'compiler-artifact' -and $_.target.name -eq '1500px-export' -and $_.executable }
    if ($LASTEXITCODE -ne 0 -or @($artifact).Count -ne 1) {
        throw '无法确定本次构建的发布程序，已停止打包。'
    }

    $hash = (Get-FileHash -LiteralPath $artifact.executable -Algorithm SHA256).Hash.ToLowerInvariant()
    [void][IO.Directory]::CreateDirectory($dist)
    [IO.File]::Copy($artifact.executable, $destination, $true)
    if ((Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash -ne $hash) {
        throw '发布文件与构建结果不一致，校验失败。'
    }
    [IO.File]::WriteAllText("$destination.sha256", "$hash  $name`n")
    # Stable ASCII names match the existing GitHub Releases download URLs.
    $github = Join-Path $dist 'github'
    [void][IO.Directory]::CreateDirectory($github)
    $asset = Join-Path $github '1500px-export.exe'
    [IO.File]::Copy($destination, $asset, $true)
    $info = Get-Item -LiteralPath $asset
    if ($info.VersionInfo.ProductName -ne '151500PX-Export' -or
        $info.VersionInfo.FileVersion -notmatch '^\d+\.\d+\.\d+$' -or
        (Get-FileHash -LiteralPath $asset -Algorithm SHA256).Hash -ne $hash) {
        throw 'GitHub 发布文件的产品、版本或摘要校验失败。'
    }
    [IO.File]::WriteAllText("$asset.sha256", "$hash  1500px-export.exe`n")
    $manifest = [ordered]@{
        version = $info.VersionInfo.FileVersion
        size = $info.Length
        sha256 = $hash
    } | ConvertTo-Json
    [IO.File]::WriteAllText((Join-Path $github '1500px-export-update.json'), $manifest)
    Write-Output $destination
}
finally {
    Pop-Location
}
