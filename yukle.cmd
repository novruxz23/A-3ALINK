@echo off 
cd /d "%%~dp0" 
git config --global user.name "novruxz23" 
git config --global user.email "novruxz23@users.noreply.github.com" 
git init 
git add . 
git commit -m "Initial commit" 
git branch -M main 
git remote remove origin >nul 2>&1 
git remote add origin https://github.com/novruxz23/halisaha-app.git 
git push -u origin main --force 
pause
