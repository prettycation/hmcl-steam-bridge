@echo off
setlocal
chcp 65001 >nul
pushd "%~dp0" || exit /b 1
node -e "process.exit(Number(process.versions.node.split('.')[0]) >= 20 ? 0 : 1)"
if errorlevel 1 (
  echo Node.js 20 or later is required on PATH.
) else (
  node probe.cjs login
)
popd
pause
