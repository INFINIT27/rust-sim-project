# Builds the package and checks it, stopping at the first check that fails: what to run before a
# push. GitHub runs only the formatting, the lints, the physics tests and the proofs.
#
#   powershell -ExecutionPolicy Bypass -File tools/check.ps1
#   powershell -ExecutionPolicy Bypass -File tools/check.ps1 -Heavy   # the tests of minutes too
#
# It needs a GPU. The Lean proofs need Lean, and are said to be skipped without it.

param([switch] $Heavy)

Set-Location (Split-Path $PSScriptRoot -Parent)

# Linking many test programs at once can use up Windows' paging file (os error 1455).
if (-not $env:CARGO_BUILD_JOBS) { $env:CARGO_BUILD_JOBS = '6' }

$script:step = 0
function Invoke-Check([string] $name, [scriptblock] $check) {
    $script:step++
    Write-Host "== $script:step. $name" -ForegroundColor Cyan
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $global:LASTEXITCODE = 0
    & $check
    if ($LASTEXITCODE -ne 0) {
        Write-Host "FAILED: $name" -ForegroundColor Red
        exit 1
    }
    Write-Host ("   passed in {0:N0} s" -f $clock.Elapsed.TotalSeconds) -ForegroundColor Green
}

# Runs the unit tests with `$asked`, noting those that take longer than an untagged test may
# (.claude/steering/tests.md). The harness gives times only when told it may use what is unstable; told
# here and not for the build, which would otherwise start over.
$slowSeconds = 30
$script:slow = @()
function Invoke-UnitTests([string[]] $asked) {
    $built = cargo test --locked @features --lib --no-run --message-format=json |
        Where-Object { $_ -match '"executable":"' } | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { return }
    $env:RUSTC_BOOTSTRAP = '1'
    & $built.executable -Z unstable-options --report-time @asked | ForEach-Object {
        if ($_ -match '^test (\S+).* <([\d.]+)s>$' -and [double] $Matches[2] -gt $slowSeconds) {
            $script:slow += '{0,5:N0} s  {1}' -f [double] $Matches[2], $Matches[1]
        }
        $_
    }
    Remove-Item Env:RUSTC_BOOTSTRAP
}

Invoke-Check 'Formatting' { cargo fmt --check }
Invoke-Check 'Lints' { cargo clippy --all-targets --locked -- -D warnings }
# Without the feature such a test does not compile, so it need not be built.
Invoke-Check 'No GPU test left unmarked' { cargo check --locked --no-default-features --lib --profile test }
# A list, even if empty, so that it adds no argument of its own.
$features = @()
if ($Heavy) { $features = @('--features', 'heavy-tests') }
Invoke-Check 'Build of the app and every test' { cargo test --locked @features --all-targets --no-run }
Invoke-Check 'Integration tests' { cargo test --locked @features --bins --test '*' }
Invoke-Check 'Unit tests but the GPU ones' { Invoke-UnitTests '--skip', 'gpu_tests::' }
# Four at a time: all at once they ask more of the GPU than it has, and some find none. After the others,
# not beside them: some wait for the GPU no longer than so many seconds, and one failed on a busy processor.
Invoke-Check 'GPU tests' { Invoke-UnitTests 'gpu_tests::', '--test-threads=4' }
Invoke-Check 'Doc tests' { cargo test --locked --doc }

# Where Lean's installer puts it, for a shell opened before that was on the path.
$env:PATH += ";$HOME\.elan\bin"
if (Get-Command lake -ErrorAction SilentlyContinue) {
    Push-Location proofs
    Invoke-Check 'Proofs' { lake build --wfail }
    Invoke-Check 'The values the tests are held to are the proofs''' {
        $said = (lake exe values) -join "`n"
        $kept = (Get-Content values.csv) -join "`n"
        if ($said -ne $kept) {
            Write-Host 'proofs/values.csv is not what `lake exe values` says.'
            $global:LASTEXITCODE = 1
        }
    }
    Pop-Location
} else {
    Write-Host 'SKIPPED: the Lean proofs, as Lean is not installed.' -ForegroundColor Yellow
}

Write-Host 'Every check passed.' -ForegroundColor Green
if (-not $Heavy) {
    Write-Host 'The heavy tests were not run: -Heavy runs them too.'
    if ($script:slow) {
        Write-Host "Over $slowSeconds s and not tagged heavy (see .claude/steering/tests.md):" -ForegroundColor Yellow
        $script:slow | ForEach-Object { Write-Host $_ -ForegroundColor Yellow }
    }
}
