@echo off
rem Chay RamGuard an khong cua so (tiet kiem RAM cua cua so console). Mo lai ramguard.exe de tat.
cd /d "%~dp0"
rem Dung "start" de cua so console dong ngay, khong doi ramguard.exe thoat.
start "" "%~dp0ramguard.exe" --an
