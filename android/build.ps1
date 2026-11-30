# Builds the Android app (Rust core, Kotlin bindings, APK) in one step.
#
#   .\build.ps1                      build the debug APK into ..\dist
#   .\build.ps1 -Release             build the signed release APK (..\dist\OrbitReader.apk)
#   .\build.ps1 -Install             also install it on the connected device
#   .\build.ps1 -Install -Device 127.0.0.1:16448   connect to an emulator first
#
# The release APK is signed with the permanent key named in local.properties
# (signing.storeFile, signing.storePassword, signing.keyAlias). Keep a copy of
# that key file: without it no update can be installed over the app.
param(
    [switch]$Install,
    [switch]$Release,
    [string]$Device
)

$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    if (-not $env:JAVA_HOME) {
        $studioJbr = Join-Path $env:ProgramFiles 'Android\Android Studio\jbr'
        if (Test-Path (Join-Path $studioJbr 'bin\java.exe')) {
            $env:JAVA_HOME = $studioJbr
        }
    }
    if (-not $env:JAVA_HOME) { throw 'JDK not found: install Android Studio or set JAVA_HOME.' }

    if (-not (Test-Path 'local.properties')) {
        $sdk = $env:ANDROID_HOME
        if (-not $sdk) { $sdk = Join-Path $env:LOCALAPPDATA 'Android\Sdk' }
        if (-not (Test-Path $sdk)) { throw "Android SDK not found at $sdk" }
        "sdk.dir=$($sdk -replace '\\', '/')" | Out-File -FilePath 'local.properties' -Encoding ascii
    }

    if ($Release) {
        if (-not (Select-String -Path 'local.properties' -Pattern '^signing\.storeFile=' -Quiet)) {
            throw 'No signing key in local.properties (signing.storeFile, signing.storePassword, signing.keyAlias).'
        }
        $task = ':app:assembleRelease'
        $apk = 'app\build\outputs\apk\release\app-release.apk'
        $name = 'OrbitReader.apk'
    } else {
        $task = ':app:assembleDebug'
        $apk = 'app\build\outputs\apk\debug\app-debug.apk'
        $name = 'OrbitReader-debug.apk'
    }

    & .\gradlew.bat $task --console=plain
    if ($LASTEXITCODE -ne 0) { throw 'Build failed. See the Gradle output above.' }

    if (-not (Test-Path $apk)) { throw "APK not found: $apk" }
    $dist = Join-Path (Split-Path $PSScriptRoot -Parent) 'dist'
    New-Item -ItemType Directory -Path $dist -Force | Out-Null
    $target = Join-Path $dist $name
    Copy-Item $apk $target -Force
    Write-Output "APK: $target ($([math]::Round((Get-Item $target).Length / 1MB, 1)) MB)"

    if ($Install) {
        $adb = 'C:\adb\adb.exe'
        if (-not (Test-Path $adb)) {
            $adb = Join-Path $env:LOCALAPPDATA 'Android\Sdk\platform-tools\adb.exe'
        }
        if (-not (Test-Path $adb)) { throw 'adb not found.' }
        $target_args = @()
        if ($Device) {
            & $adb connect $Device | Out-Null
            $target_args = @('-s', $Device)
        }
        & $adb @target_args install -r $target
        if ($LASTEXITCODE -ne 0) { throw 'Install failed.' }
        & $adb @target_args shell am start -n dev.orbit.reader/.MainActivity | Out-Null
        Write-Output 'Installed and started.'
    }
} finally {
    Pop-Location
}
