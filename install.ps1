& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'

    if ([System.Environment]::OSVersion.Platform -ne 'Win32NT') {
        throw "install.ps1 currently supports Windows only."
    }

    if ([System.Environment]::Is64BitOperatingSystem -eq $false) {
        throw "spinner currently supports 64-bit Windows (x86_64) only."
    }

    # Ensure TLS 1.2 on older Windows PowerShell 5.1 installations.
    try {
        [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    } catch {
        # Ignore if runtime already restricts/manages protocol selection.
    }

    $repo = "dicammmmm/spinner"
    $target = "x86_64-pc-windows-msvc"
    $version = $env:SPINNER_VERSION
    if ($version) {
        $tag = if ($version.StartsWith("v")) { $version } else { "v$version" }
        $baseUrl = "https://github.com/$repo/releases/download/$tag"
    } else {
        $tag = "latest"
        $baseUrl = "https://github.com/$repo/releases/latest/download"
    }

    $installDir = if ($env:SPINNER_INSTALL_DIR) {
        $env:SPINNER_INSTALL_DIR
    } else {
        Join-Path $env:LOCALAPPDATA "spinner\bin"
    }

    $tempDir = Join-Path ([System.IO.Path]::GetTempPath()) ("spinner-install-" + [System.Guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Path $tempDir -Force | Out-Null

    try {
        Write-Host "Downloading checksums for spinner ($tag)..."
        $sumsPath = Join-Path $tempDir "SHA256SUMS.txt"
        Invoke-WebRequest -Uri "$baseUrl/SHA256SUMS.txt" -OutFile $sumsPath -UseBasicParsing

        $expectedHash = $null
        $assetName = $null
        foreach ($line in Get-Content -Path $sumsPath) {
            if ($line -match '^([0-9a-fA-F]{64})\s+\*?(spinner-.*-' + [regex]::Escape($target) + '\.zip)$') {
                $expectedHash = $Matches[1].ToLowerInvariant()
                $assetName = $Matches[2]
                break
            }
        }

        if (-not $assetName -or -not $expectedHash) {
            throw "Could not find a $target release archive in SHA256SUMS.txt."
        }

        $zipPath = Join-Path $tempDir $assetName
        Write-Host "Downloading $assetName..."
        Invoke-WebRequest -Uri "$baseUrl/$assetName" -OutFile $zipPath -UseBasicParsing

        $actualHash = (Get-FileHash -Path $zipPath -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($actualHash -ne $expectedHash) {
            throw "Checksum mismatch for $assetName (expected $expectedHash, got $actualHash)."
        }
        Write-Host "Checksum verified."

        $extractDir = Join-Path $tempDir "extract"
        Expand-Archive -Path $zipPath -DestinationPath $extractDir -Force

        $exeSource = Join-Path $extractDir "spinner.exe"
        if (-not (Test-Path $exeSource)) {
            $found = Get-ChildItem -Path $extractDir -Filter "spinner.exe" -Recurse | Select-Object -First 1
            if (-not $found) {
                throw "spinner.exe was not found inside $assetName."
            }
            $exeSource = $found.FullName
        }

        New-Item -ItemType Directory -Path $installDir -Force | Out-Null
        $exeDest = Join-Path $installDir "spinner.exe"
        Copy-Item -Path $exeSource -Destination $exeDest -Force
        $icoSource = Join-Path $extractDir "spinner.ico"
        if (Test-Path $icoSource) {
            Copy-Item -Path $icoSource -Destination (Join-Path $installDir "spinner.ico") -Force
        }

        $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
        $entries = @()
        if ($userPath) {
            $entries = $userPath -split ';' | Where-Object { $_ -ne '' }
        }
        $normalizedInstall = $installDir.TrimEnd('\')
        $alreadyInUserPath = $entries | Where-Object { $_.TrimEnd('\') -ieq $normalizedInstall }
        if (-not $alreadyInUserPath) {
            $newUserPath = (@($entries) + $installDir) -join ';'
            [Environment]::SetEnvironmentVariable("Path", $newUserPath, "User")
            Write-Host "Added $installDir to your user PATH."
        }

        $sessionEntries = ($env:Path -split ';') | Where-Object { $_ -ne '' }
        $alreadyInSession = $sessionEntries | Where-Object { $_.TrimEnd('\') -ieq $normalizedInstall }
        if (-not $alreadyInSession) {
            $env:Path = "$installDir;$env:Path"
        }

        $installedVersion = & $exeDest --version
        Write-Host "Installed $installedVersion to $exeDest"
        if (-not $env:SPINNER_NO_SHORTCUT) {
            try {
                & $exeDest shortcut install | Out-Null
                Write-Host "Created Start Menu shortcut ('spinner'). Launch it from Start Menu to pin to your taskbar."
            } catch {
                Write-Host "Note: could not create Start Menu shortcut (run 'spinner shortcut install' later)."
            }
        }
        Write-Host "Run 'spinner setup' to complete first-time setup (Spotify Soloist is downloaded separately)."
        if (-not $alreadyInUserPath) {
            Write-Host "Open a new terminal if 'spinner' is not recognized in other windows."
        }
    } finally {
        if (Test-Path $tempDir) {
            Remove-Item -Path $tempDir -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}
