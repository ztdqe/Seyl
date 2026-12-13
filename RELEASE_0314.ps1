$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
function Run([string]$program, [string[]]$argv) {
    & $program @argv
    if ($LASTEXITCODE -ne 0) { throw "$program failed ($LASTEXITCODE)" }
}
function GitText([string[]]$argv) {
    $s = & git @argv
    if ($LASTEXITCODE -ne 0) { throw "git failed: $argv" }
    return ($s -join "`n").Trim()
}
try {
    if ((GitText @('branch','--show-current')) -ne 'main') { throw 'Switch to main first.' }
    $remote = GitText @('remote','get-url','origin')
    if ($remote -notmatch '^(https://github\.com/|git@github\.com:|ssh://git@github\.com/)ztdqe/ZBrowser(\.git)?/?$') { throw 'Unexpected origin. Use the ZBrowser repository.' }
    Run 'git' @('fetch','origin','main','--tags')
    if ((GitText @('rev-parse','HEAD')) -ne (GitText @('rev-parse','origin/main'))) { throw 'Local main differs from origin/main. Stop and inspect; no force push.' }
    if (GitText @('tag','--list','v0.3.14')) { throw 'v0.3.14 already exists. Stop and inspect.' }
    if (GitText @('diff','--cached','--name-only')) { throw 'Unstage existing changes first; no unrelated files will be committed.' }
    $key = (Get-Content 'assets/update-public-key.hex' -Raw).Trim()
    if ($key -ne '1b03013d846be29bddebce290cf9f0aaf501d906b7ab8e872a83c2f6b100d3fb') { throw 'Public update key differs from the published key. Do not rotate or regenerate it.' }
    if (-not (Test-Path 'Cargo.lock')) { throw 'Restore existing Cargo.lock from the repository first.' }
    if ((Get-Content 'Cargo.toml' -Raw) -notmatch '(?m)^version\s*=\s*"0\.3\.14"') { throw 'Incorrect release version.' }
    $env:Path = "$env:USERPROFILE\.cargo\bin;" + $env:Path
    # Refresh the workspace package version in the existing lockfile; no dependency upgrades requested.
    Run 'cargo' @('metadata','--format-version','1','--filter-platform','x86_64-pc-windows-msvc') | Out-Null
    Run 'cargo' @('metadata','--locked','--format-version','1','--filter-platform','x86_64-pc-windows-msvc') | Out-Null
    Run 'cargo' @('test','--locked','--target','x86_64-pc-windows-msvc')
    Run 'cargo' @('build','--locked','--release','--target','x86_64-pc-windows-msvc')
    $paths = @('Cargo.toml','README.md','CHANGELOG.md','QUICKSTART.txt','RELEASE_NOTES.md','PRIVACY.md','assets/link-routing.js','assets/shell.html','src/browser.rs','src/main.rs','src/patch_logic.rs','scripts/test_hotfix_0314.py','scripts/test_patch_0314.py','Cargo.lock')
    Run 'git' (@('add','--') + $paths)
    Run 'git' @('diff','--cached','--stat')
    Run 'git' @('diff','--cached','--check')
    $changed = @(git diff --cached --name-only)
    if ($LASTEXITCODE -ne 0 -or $changed.Count -eq 0) { throw 'No staged release changes.' }
    foreach ($p in $changed) { if ($paths -notcontains $p) { throw "Unexpected staged file: $p" } }
    Write-Host 'Windows build and Rust tests passed. Review the staged changes. This creates a draft release, NOT a published release.'
    if ((Read-Host 'Type RELEASE to commit and push v0.3.14') -cne 'RELEASE') { throw 'Cancelled before commit and push.' }
    Run 'git' @('commit','-m','Release Z Browser 0.3.14 Beta')
    Run 'git' @('tag','-a','v0.3.14','-m','Z Browser 0.3.14 Beta')
    Run 'git' @('push','--atomic','origin','main','refs/tags/v0.3.14')
    Write-Host 'Pushed. Open GitHub Actions and wait for the draft. Sign the actual release files locally.' -ForegroundColor Green
    Start-Process 'https://github.com/ztdqe/ZBrowser/actions'
} catch {
    Write-Host $_ -ForegroundColor Red
    Write-Host 'Stopped. Do not force push or recreate the key. If a commit/tag was created, inspect git status and the remote before retrying.'
    exit 1
}
