@echo off
setlocal
echo ===================================================
echo   Skate 3 PC (Rust Engine) - Instalador de Assets
echo ===================================================
echo.
echo Para jogar, voce precisa dos arquivos da sua copia
echo original do Skate 3 (Xbox 360).
echo.
echo Na janela que vai abrir, selecione:
echo  - O arquivo default.xex (dentro da pasta do jogo)
echo  - Ou o arquivo .ISO do Skate 3
echo.
echo Abrindo o instalador...
python "tools\setup.py" --base "bin\data" --game-exe "bin\skate3rust.exe"
echo.
echo Se a extracao concluiu com sucesso, execute:
echo   bin\skate3rust.exe
echo.
pause
