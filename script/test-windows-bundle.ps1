#!/usr/bin/env pwsh

$ErrorActionPreference = 'Stop'

function Assert-Equal($Actual, $Expected, [string]$Message) {
    if ($Actual -cne $Expected) {
        throw "${Message}: expected '$Expected', got '$Actual'"
    }
}

function Assert-File([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        throw "Missing staged file: $Path"
    }
}

$repository = Split-Path -Parent $PSScriptRoot
$taskRoot = [IO.Path]::GetFullPath((Join-Path $repository 'target'))
$testRoot = Join-Path $taskRoot "windows-bundle-test-$([guid]::NewGuid().ToString('N'))"
$savedEnvironment = @{}
foreach ($name in @('ZED_WORKSPACE', 'RELEASE_VERSION', 'GITHUB_ENV', 'ALLOW_MISSING_LICENSES', 'QMR_APPX_PUBLISHER')) {
    $savedEnvironment[$name] = [Environment]::GetEnvironmentVariable($name)
}

# Import only the production functions; the script entry point configures build
# tools and downloads dependencies, which these fixture tests must not execute.
$parseErrors = $null
$tokens = $null
$bundle = [Management.Automation.Language.Parser]::ParseFile(
    (Join-Path $PSScriptRoot 'bundle-windows.ps1'), [ref]$tokens, [ref]$parseErrors)
if ($parseErrors.Count) { throw $parseErrors[0] }
foreach ($name in @('BuildZedAndItsFriends', 'MakeAppx', 'CollectFiles', 'BuildInstaller')) {
    $definition = $bundle.Find({
        param($node)
        $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq $name
    }, $false)
    if (-not $definition) { throw "Missing bundler function: $name" }
    . ([scriptblock]::Create($definition.Extent.Text))
}

function cargo {
    $script:cargoCalls += ,@($args)
}

function Get-ChildItem {
    param([string]$Path, [switch]$Recurse, [string]$Filter)
    Assert-Equal $Path 'C:\Program Files (x86)\Windows Kits\10\bin' 'SDK discovery path'
    Assert-Equal $Filter 'makeappx.exe' 'SDK discovery filter'
    [pscustomobject]@{ FullName = $script:fakeMakeAppx }
}

function Start-Process {
    param([string]$FilePath, [string[]]$ArgumentList, [switch]$NoNewWindow, [switch]$Wait, [switch]$PassThru)
    Assert-Equal (Split-Path -Leaf $FilePath) 'ISCC.exe' 'Only Inno Setup may be invoked'
    Assert-File $ArgumentList[0]
    $script:compilerDefinitions = @{}
    foreach ($argument in $ArgumentList | Select-Object -Skip 1) {
        if ($argument -notmatch '^/d([^=]+)="(.*)"$') { throw "Unexpected compiler argument: $argument" }
        $script:compilerDefinitions[$Matches[1]] = $Matches[2]
    }
    [pscustomobject]@{ ExitCode = 0 }
}

function Test-LicenseNotices {
    function cargo {
        if ($args[0] -eq 'install') {
            Assert-Equal $args[[Array]::IndexOf($args, '--features') + 1] 'cli' 'Build the cargo-about executable'
            return
        }
        if ($args[1] -eq '--version') { return "cargo-about $CARGO_ABOUT_VERSION" }
        Assert-Equal ($args -contains '--fail') (-not $env:ALLOW_MISSING_LICENSES) 'Require licenses by default'
        Assert-Equal $args[[Array]::IndexOf($args, '-o') + 1] $output 'License output path'
        Set-Content -LiteralPath $output -Value 'Code &quot;license&quot;'
    }
    $output = Join-Path $testRoot 'licenses.md'
    foreach ($allowMissing in @($null, '1')) {
        $env:ALLOW_MISSING_LICENSES = $allowMissing
        & "$PSScriptRoot/generate-licenses.ps1" $output 6>$null
        $notices = (Get-Content -LiteralPath $output) -join "`n"
        foreach ($path in @('assets/themes/LICENSES', 'assets/icons/LICENSES')) {
            $notice = (Get-Content -LiteralPath $path) -join "`n"
            Assert-Equal $notices.Contains($notice) $true "Preserve $path"
        }
        Assert-Equal $notices.Contains('Code "license"') $true 'Include decoded code licenses'
    }
    Write-Host 'PASS: License notices and missing-license handling'
}

function Test-InstallerMessages {
    $resources = Join-Path $repository 'crates/zed/resources/windows'
    Copy-Item -Path "$resources/messages", "$resources/*.ico" -Destination $innoDir -Recurse
    $definitions = $compilerDefinitions.Clone()
    $definitions.SourceDir = $repository
    $arguments = foreach ($key in $definitions.Keys) { "/d$key=$($definitions[$key])" }
    $output = & $env:QMR_ISCC /O- "$innoDir/zed.iss" @arguments 2>&1
    if ($LASTEXITCODE -ne 0) { throw ($output -join "`n") }
    $warnings = $output -match '^Warning: .*?(simplifiedChinese|\.isl|UninstallRun)'
    if ($warnings) { throw ($warnings -join "`n") }
    Write-Host 'PASS: Inno Setup translations and uninstall entries'
}

function Test-UpgradeTaskCleanup([string]$Installer, $Definitions, [string]$Directory) {
    $associations = Join-Path $Directory 'file-associations.iss'
    Assert-File $associations
    $entries = [regex]::Matches((Get-Content -LiteralPath $associations -Raw),
        '(?m)^#emit (Text)?FileAssociation\("([A-Za-z0-9_+-]+)", "([^"'']+)"(?:, (1))?\)\r?$')
    Assert-Equal $entries.Count 142 'Preserve every registered file type'
    $extensions = @($entries | ForEach-Object { $_.Groups[2].Value })
    Assert-Equal @($extensions | Sort-Object -Unique).Count $entries.Count 'No duplicate file types'
    Assert-Equal @($entries | Where-Object { $_.Groups[1].Success }).Count 121 'Identify known text formats only'
    Assert-Equal @($entries | Where-Object { $_.Groups[4].Success }).Count 4 'Keep visible dotfile extensions'
    Assert-Equal ([regex]::Matches($Installer, '#include "file-associations\.iss"')).Count 2 'Use one list for registration and cleanup'
    Assert-Equal $Installer.Contains("RemoveOwnedAssociation('.") $true 'Expand cleanup for each listed file type'
    Assert-Equal $Installer.Contains("DeleteMatchingValue(Key + '\DefaultIcon', '', ExpandConstant('{#TextFileIcon}'))") $true 'Keep user-configured icons'
    Assert-Equal $Installer.Contains("DeleteMatchingValue(Key, 'AlwaysShowExt', '')") $true 'Only clean up the installed flag'
    Assert-Equal $Installer.Contains("RegValueExists(HKLM, 'Software\Classes\' + Extension, 'PerceivedType')") $true 'Respect machine-wide file type information'
    Assert-Equal $Installer.Contains('Flags: createvalueifdoesntexist; Tasks: associatewithfiles') $true 'Respect per-user file type information'
    Assert-Equal $Installer.Contains('Add-AppxPackage') $false 'Do not interpolate installer paths into PowerShell'
    Assert-Equal $Installer.Contains('Remove-AppxPackage') $false 'Use the native helper on uninstall'
    Assert-Equal ($Installer -match '(?s)Source: "[^"]+\\explorer_command_helper.exe".*?Source: "[^"]+\.appx".*?BeforeInstall: RemoveAppxPackage.*?Source: "[^"]+\.dll"') $true 'Install the helper before removing the previous package'
    Assert-Equal $Installer.Contains("WizardIsTaskSelected('addcontextmenufiles') and WizardIsTaskSelected('addcontextmenufolders')") $true 'Keep partial context menu selections'
    Assert-Equal ($Installer -match 'ssInstall then begin\s+ReadPreviousTasks\(\);') $true 'Read the prior selection before replacing installer metadata'
    Assert-Equal $Installer.Contains("Uninstall\{#AppId}_is1") $true 'Read only this channel'
    Assert-Equal $Installer.Contains("'Inno Setup: App Path'") $true 'Check the previous installation directory'
    Assert-Equal $Installer.Contains("CompareText(InstalledPath, ExpandConstant('{app}')) = 0") $true 'Keep tasks from other installations'
    Assert-Equal $Installer.Contains("'Inno Setup: Selected Tasks'") $true 'Check the previous task selection'
    foreach ($task in 'desktopicon', 'associatewithfiles') {
        Assert-Equal $Installer.Contains("if TaskWasRemoved('$task') then") $true "Only remove a previously installed $task"
    }
    Assert-Equal ($Installer -match "Pos\(',' \+ TaskName \+ ',', PreviousTasks\) > 0\)\s+and not WizardIsTaskSelected\(TaskName\)") $true 'Check both task selections'
    Assert-Equal $Installer.Contains("CompareText(AppId, '{#AppUserId}') <> 0") $true 'Check the channel of the file class'
    Assert-Equal $Installer.Contains("DeleteMatchingValue(OpenWith, ProgId, '')") $true 'Remove only our Open With entry'
    Assert-Equal $Installer.Contains("CompareText(Target, ExpandConstant('{app}\{#AppExeName}.exe')) = 0") $true 'Check the shortcut target'
    Assert-Equal $Installer.Contains("(Arguments = '')") $true 'Preserve shortcuts with custom arguments'
    Assert-Equal $Installer.Contains("(Hotkey = '')") $true 'Preserve shortcuts with hotkeys'
    Assert-Equal $Installer.Contains("CompareText(WorkingDir, ExpandConstant('{app}')) = 0") $true 'Preserve a custom working directory'
    Assert-Equal $Installer.Contains('Icon := Shortcut.IconLocation;') $true 'Check for customized shortcut icons'
    Assert-Equal $Installer.Contains('(Shortcut.WindowStyle = 1)') $true 'Keep a custom window style'
    $taskList = [regex]::Match($Installer, "PreviousTasks := '([^']+)' \+ Lowercase\(Tasks\) \+ '([^']+)';")
    Assert-Equal $taskList.Success $true 'Check full task names, not substrings'
    foreach ($prior in @('', 'associatewithfiles', 'mydesktopicon', 'desktopicon', 'DESKTOPICON,associatewithfiles')) {
        $names = $taskList.Groups[1].Value + $prior.ToLowerInvariant() + $taskList.Groups[2].Value
        Assert-Equal $names.Contains(',desktopicon,') ('desktopicon' -in ($prior -split ',')) "Previous selection: $prior"
    }
    $guard = [regex]::Matches($Installer, "if not DeleteMatchingValue\(Key \+ '\\shell\\open\\command', '', ExpandConstant\('([^']+)'\)\) then\s+Exit;")
    Assert-Equal $guard.Count 2 'Protocols and file classes both require matching open commands'
    $app = "C:\Program Files\$($Definitions.AppName)"
    $owned = $guard[1].Groups[1].Value.Replace('{app}', $app).Replace('{#AppExeName}', $Definitions.AppExeName)
    Assert-Equal $owned ('"{0}\QMRZed.exe" "%1"' -f $app) 'Match the old file association command'
}

function Test-LegacyProtocolMigration([string]$Installer, $Definitions) {
    $entries, $code = $Installer -split '(?m)^\[Code\]', 2
    # An earlier QMR install logged an unconditional delete of the entire zed key.
    # A foreign handler installed after our upgrade must outlive the uninstaller.
    $mode = [regex]::Match($entries, '(?m)^UninstallLogMode=(\w+)').Groups[1].Value
    Assert-Equal ($entries -match '(?m)^UsePreviousTasks=yes') $true 'Keep earlier component choices when replacing the log'
    Assert-Equal ($entries -match '(?im)^Root:.*\\\{#UrlScheme\}.*uninsdelete') $false 'Do not unconditionally delete a reassigned handler'
    Assert-Equal $entries.Contains('Software\Classes\zed') $false 'Never register or blindly delete the upstream protocol'
    Assert-Equal $code.Contains("Key := 'Software\Classes\' + Scheme;") $true 'Check the user registration for the selected scheme'
    Assert-Equal $code.Contains('CompareText(Actual, Expected) = 0') $true 'Only remove exact legacy values'
    Assert-Equal $code.Contains('RegDeleteKeyIfEmpty(HKCU, Key);') $true 'Preserve unrelated handler data'
    $upgradeScheme = [regex]::Match($code, "ssPostInstall then\s+begin\s+RemoveOwnedProtocol\('([^']+)'\);").Groups[1].Value
    $removeScheme = [regex]::Match($code, "CurUninstallStep <> usUninstall then begin\s+exit;\s+end;\s+RemoveOwnedProtocol\('([^']+)'\);").Groups[1].Value
    $removeScheme = $removeScheme.Replace('{#UrlScheme}', $Definitions.UrlScheme)
    Assert-Equal $upgradeScheme 'zed' 'Migrate after a successful installation'
    Assert-Equal $removeScheme $Definitions.UrlScheme 'Release only the matching channel when uninstalling'

    # Expand the installer guard for this channel, without touching the host registry.
    $guard = [regex]::Match($code, "if not DeleteMatchingValue\(Key \+ '\\shell\\open\\command', '', ExpandConstant\('([^']+)'\)\) then\s+Exit;")
    Assert-Equal $guard.Success $true 'Stop migration if the command is not ours'
    $app = "C:\Program Files\$($Definitions.AppName)"
    $owned = $guard.Groups[1].Value.Replace('{app}', $app).Replace('{#AppExeName}', $Definitions.AppExeName)
    $previous = '"{0}\QMRZed.exe" "%1"' -f $app
    Assert-Equal ($owned -ieq $previous) $true 'Release the previous zed:// association for this channel'
    foreach ($foreign in @('', '"C:\Program Files\Zed\Zed.exe" "%1"', '"C:\Other\QMRZed.exe" "%1"', "$previous --custom")) {
        Assert-Equal ($owned -ieq $foreign) $false "Do not remove a foreign or customized command: $foreign"
        $handlers = @{ zed = $previous; $Definitions.UrlScheme = $owned }
        if ($handlers[$upgradeScheme] -ieq $owned) { $handlers.Remove($upgradeScheme) }
        Assert-Equal $handlers.ContainsKey('zed') $false 'Upgrade releases an owned zed:// handler'
        $handlers['zed'] = $foreign
        foreach ($current in @($owned, $foreign)) {
            $handlers[$Definitions.UrlScheme] = $current
            if ($handlers[$removeScheme] -ieq $owned) { $handlers.Remove($removeScheme) }
            if ($mode -ne 'overwrite') { $handlers.Remove('zed') }
            Assert-Equal $handlers['zed'] $foreign 'Do not replay the old delete during uninstall'
            Assert-Equal $handlers.ContainsKey($Definitions.UrlScheme) ($current -ne $owned) 'Keep a reassigned fork protocol'
        }
    }
}

try {
    New-Item -ItemType Directory -Path $testRoot -Force | Out-Null
    Push-Location $repository
    try {
        Test-LicenseNotices
    } finally {
        Pop-Location
    }
    $fakeMakeAppx = Join-Path $testRoot 'sdk\x64\makeappx.exe'
    Set-Item -LiteralPath "Function:$fakeMakeAppx" -Value {
        Assert-Equal $args[0] 'pack' 'Appx command'
        $manifestDirectory = $args[[Array]::IndexOf($args, '/d') + 1]
        Assert-File (Join-Path $manifestDirectory 'AppxManifest.xml')
        Set-Content -LiteralPath $args[[Array]::IndexOf($args, '/p') + 1] -Value 'appx fixture'
    }

    foreach ($Architecture in @('x86_64', 'aarch64')) {
        foreach ($channel in @('stable', 'preview', 'nightly', 'dev')) {
            $env:QMR_APPX_PUBLISHER = if ($channel -eq 'dev') { 'CN=Test Publisher' } else { $null }
            $caseRoot = Join-Path $testRoot "$Architecture-$channel"
            $env:ZED_WORKSPACE = $caseRoot
            $env:RELEASE_VERSION = if ($channel -eq 'preview') { '2026.12.19-pre.12' } else { '2026.12.19' }
            $env:GITHUB_ENV = $null
            $CargoOutDir = "target/$Architecture-pc-windows-msvc/release"
            $target = "$Architecture-pc-windows-msvc"
            $innoDir = Join-Path $caseRoot 'inno'
            foreach ($directory in @($CargoOutDir, 'inno', 'inno/make_appx', 'inno/appx', 'inno/bin',
                    'crates/explorer_command_injector', 'crates/zed/resources',
                    'conpty/build/native/runtimes/x64', 'conpty/build/native/runtimes/arm64',
                    'conpty/runtimes/win-x64/native', 'conpty/runtimes/win-arm64/native')) {
                New-Item -ItemType Directory -Path (Join-Path $caseRoot $directory) -Force | Out-Null
            }
            Copy-Item -Path "$repository/crates/explorer_command_injector/AppxManifest*.xml" -Destination "$caseRoot/crates/explorer_command_injector"
            $iconName = if ($channel -eq 'stable') { 'app-icon.png' } else { "app-icon-$channel.png" }
            Copy-Item -LiteralPath "$repository/crates/zed/resources/$iconName" -Destination "$caseRoot/crates/zed/resources"
            foreach ($file in @('zed.sh', 'zed.iss', 'file-associations.iss')) {
                Copy-Item -LiteralPath "$repository/crates/zed/resources/windows/$file" -Destination $innoDir
            }
            foreach ($file in @('qmrzed.exe', 'zed.exe', 'cli.exe', 'explorer_command_helper.exe', 'explorer_command_injector.dll')) {
                Set-Content -LiteralPath (Join-Path "$caseRoot/$CargoOutDir" $file) -Value $file -NoNewline
            }
            foreach ($file in @('conpty/build/native/runtimes/x64/OpenConsole.exe',
                    'conpty/build/native/runtimes/arm64/OpenConsole.exe',
                    'conpty/runtimes/win-x64/native/conpty.dll', 'conpty/runtimes/win-arm64/native/conpty.dll')) {
                Set-Content -LiteralPath (Join-Path $caseRoot $file) -Value 'dependency fixture'
            }

            $script:cargoCalls = @()
            $script:compilerDefinitions = @{}
            $script:buildSuccess = $false
            $script:setupPath = $null
            $canCodeSign = $false
            Push-Location $caseRoot
            try {
                BuildZedAndItsFriends | Out-Null
                MakeAppx | Out-Null
                CollectFiles | Out-Null
                BuildInstaller 6>$null | Out-Null
                if ($env:QMR_ISCC) {
                    Test-InstallerMessages
                }
            } finally {
                Pop-Location
            }

            foreach ($file in @('QMRZed.exe', 'bin/qmrzed.exe', 'bin/qmrzed',
                    'appx/zed_explorer_command_injector.appx', 'appx/zed_explorer_command_injector.dll', 'appx/explorer_command_helper.exe')) {
                Assert-File (Join-Path $innoDir $file)
            }
            Assert-Equal (Get-Content "$innoDir/QMRZed.exe" -Raw) 'qmrzed.exe' 'Prefer the fork executable'
            Assert-Equal (Get-Content "$innoDir/bin/qmrzed.exe" -Raw) 'cli.exe' 'Install the CLI launcher'
            Assert-Equal (Get-Content "$innoDir/bin/qmrzed" -Raw) (Get-Content "$repository/crates/zed/resources/windows/zed.sh" -Raw) 'Install the shell launcher'

            [xml]$manifest = Get-Content "$innoDir/make_appx/AppxManifest.xml" -Raw
            $expectedPublisher = if ($channel -eq 'dev') { 'CN=Test Publisher' } else { 'CN=QMR Zed' }
            Assert-Equal $manifest.Package.Identity.Publisher $expectedPublisher 'Explorer package publisher'
            $scheme = if ($channel -eq 'stable') { 'qmrzed' } else { "qmrzed-$channel" }
            Assert-Equal $compilerDefinitions['UrlScheme'] $scheme 'Fork URL protocol'
            $installer = Get-Content -LiteralPath "$innoDir/zed.iss" -Raw
            Assert-Equal $installer.Contains('Software\Classes\{#UrlScheme}\shell\open\command') $true 'Register the selected protocol'
            Test-LegacyProtocolMigration $installer $compilerDefinitions
            Test-UpgradeTaskCleanup $installer $compilerDefinitions $innoDir
            Assert-Equal $installer.Contains('script\terms') $false 'Do not present upstream service terms'
            Assert-Equal $installer.Contains('Source: "LICENSE-GPL"') $true 'Keep the editor license'
            Assert-Equal $installer.Contains('Source: "LICENSE-APACHE"') $true 'Keep the Apache license'
            $application = $manifest.SelectSingleNode('//*[local-name()="Application"]')
            $comClass = $manifest.SelectSingleNode('//*[local-name()="Class"]')
            Assert-Equal $application.Id $compilerDefinitions['RegValueName'] 'Fork application ID'
            $visual = $manifest.SelectSingleNode('//*[local-name()="VisualElements"]')
            foreach ($logo in @($manifest.Package.Properties.Logo, $visual.Square150x150Logo, $visual.Square44x44Logo)) {
                Assert-File (Join-Path "$innoDir/make_appx" $logo)
            }
            Assert-File (Join-Path $innoDir $application.Executable)
            Assert-File (Join-Path $innoDir $comClass.Path)
            foreach ($verb in $manifest.SelectNodes('//*[local-name()="Verb"]')) {
                Assert-Equal $verb.Id "OpenWith$($application.Id)" 'Fork context-menu ID'
                Assert-Equal $verb.Clsid $comClass.Id 'Context-menu COM registration'
            }
            $identity = 'Sanstoolow0513.QMRZed'
            if ($channel -ne 'stable') { $identity += '.' + (Get-Culture).TextInfo.ToTitleCase($channel) }
            Assert-Equal $manifest.Package.Identity.Name $identity 'Channel package identity'
            Assert-Equal $compilerDefinitions['AppxName'] $identity 'Installer package identity'
            Assert-Equal ($compilerDefinitions['ShellNameShort'].Split('&').Count - 1) 1 'Exactly one context-menu mnemonic'
            Assert-Equal $compilerDefinitions['AppExeName'] ([IO.Path]::GetFileNameWithoutExtension($application.Executable)) 'Installer executable matches manifest'
            Assert-Equal $compilerDefinitions['AppSetupName'] "QMRZed-$Architecture" 'Branded installer filename'
            $numericVersion = if ($channel -eq 'preview') { '2026.12.19.12' } else { '2026.12.19' }
            $displayVersion = if ($channel -eq 'preview') { '2026.12.19pre12' } else { '2026.12.19' }
            Assert-Equal $compilerDefinitions['Version'] $displayVersion 'Displayed package version'
            Assert-Equal $compilerDefinitions['NumericVersion'] $numericVersion 'Windows numeric file version'
            Assert-Equal $setupPath (Join-Path $caseRoot "target/QMRZed-$Architecture.exe") 'Local installer path without GITHUB_ENV'
            Assert-Equal $buildSuccess $true 'Installer success'
            Assert-Equal $cargoCalls.Count 2 'Build editor and Explorer integration'
            foreach ($call in $cargoCalls) {
                Assert-Equal $call[[Array]::IndexOf($call, '--target') + 1] $target 'Cargo target architecture'
            }
            $explorerBuild = $cargoCalls[1]
            $featureIndex = [Array]::IndexOf($explorerBuild, '--features')
            $expectedFeature = if ($channel -in @('stable', 'preview')) { $channel } else { '' }
            $selectedFeature = if ($featureIndex -ge 0) { $explorerBuild[$featureIndex + 1] } else { '' }
            Assert-Equal $selectedFeature $expectedFeature 'Explorer DLL channel feature'
            Assert-Equal ($explorerBuild -contains '--no-default-features') ($channel -ne 'nightly') 'Isolate Explorer DLL channel'
            Write-Host "PASS: $Architecture / $channel"
        }
    }
} finally {
    foreach ($name in $savedEnvironment.Keys) {
        [Environment]::SetEnvironmentVariable($name, $savedEnvironment[$name])
    }
    $resolvedTestRoot = [IO.Path]::GetFullPath($testRoot)
    if (-not $resolvedTestRoot.StartsWith($taskRoot + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
        throw "Refusing to remove test directory outside $taskRoot"
    }
    if (Test-Path -LiteralPath $resolvedTestRoot) {
        Remove-Item -LiteralPath $resolvedTestRoot -Recurse -Force
    }
}
