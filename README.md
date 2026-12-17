# JuniosSkate

Este projeto é um fork de [SK8-ENGINE/skate-3-rust-engine](https://github.com/SK8-ENGINE/skate-3-rust-engine), um port nativo de Skate 3 para PC feito em Rust com Bevy.

Fiz esse fork apenas para jogar com amigos e testar algumas modificações pensadas para a nossa jogatina, como conexão direta por IP, tela dividida local e ajustes de menu. Não tem pretensão de substituir o projeto original nem de ser uma versão oficial.

Nenhum arquivo original da EA ou do Skate 3 vem incluído aqui. Cada pessoa precisa usar a própria cópia do jogo para extrair os dados localmente.

## O que mudou aqui

Em cima da base do `skate-3-rust-engine`, este fork tem:

- Multiplayer P2P direto por IP e porta (UDP `31030`), para jogar em LAN ou usando Radmin VPN e Hamachi sem depender da Steam.
- Tela dividida local para até 4 jogadores, com divisão horizontal ou vertical para 2 players.
- Menu de pausa e gráficos com opção de destravar FPS, ajuste de dificuldade e atalho de FPS na tecla `F3`.
- Troca rápida de skatista/skin durante a partida.
- Instalador com extração paralela usando múltiplos núcleos do processador.

## Como instalar e jogar

Você vai precisar de:

- Windows 10 ou 11 (64-bit).
- Controle compatível com XInput (Xbox 360, Xbox One, Series ou equivalente). O teclado funciona nos menus e tem alguns atalhos, mas para andar de skate de verdade precisa dos dois analógicos.
- Uma cópia do Skate 3 de Xbox 360 (`.iso` ou pasta extraída com o `default.xex`).

Para extrair os arquivos na primeira vez:

1. Abra o `setup_game.bat` na raiz da pasta.
2. Escolha a quantidade de workers para a extração (4 a 6 costuma funcionar bem na maioria dos PCs).
3. Clique em **Selecionar ISO ou default.xex** e aponte para a sua cópia do Skate 3.
4. Espere a barra chegar ao fim e feche a janela.

Depois disso, é só rodar o `PLAY.bat` ou abrir `bin\skate3rust.exe`.

## Multiplayer com amigos

O online funciona por conexão direta na porta UDP `31030`.

Para hospedar uma sessão, aperte `Esc`, entre em **Multiplayer** e clique em **Host Session**. Depois passe seu IP (da rede local, Radmin VPN ou Hamachi) para os seus amigos.

Para entrar na sessão de alguém, aperte `Esc`, vá em **Multiplayer**, digite o IP e a porta do host (por exemplo `25.42.12.99:31030`) e clique em **Join Session**.

Para jogar em tela dividida local (1 a 4 jogadores), vá em **Multiplayer**, depois em **Tela Dividida (Local)**, escolha a quantidade de telas e associe o controle de cada jogador.

## Controles e atalhos

No controle:

- Analógico esquerdo: movimentação e direção do skatista.
- Analógico direito: manobras (Flick-it).
- LT / RT: grabs.
- A / X: remada regular e goofy.
- Y: subir e descer do skate.
- LB + D-Pad Baixo: marca o checkpoint individual.
- LB + D-Pad Cima (ou LB + Back/Select): volta para o checkpoint.
- Start: no splitscreen, troca a skin do skatista na hora.
- Back / Select: abre o menu de pausa.

No teclado:

- `C` ou `1`: marca checkpoint.
- `V` ou `2`: volta para o checkpoint.
- `Enter`, `P` ou `F4`: troca a skin do skatista.
- `F3`: mostra ou esconde o contador de FPS.
- `Esc`: abre o menu de pausa.

## Como compilar

Se você quiser gerar o executável a partir do código-fonte:

1. Instale o [Rust](https://rustup.rs/) com as ferramentas C++ do Visual Studio (MSVC).
2. Instale o LLVM no caminho padrão do Windows (`C:\Program Files\LLVM`).
3. Rode `BUILD.bat` para gerar a versão release na pasta `bin\`, ou `BUILD_DEV.bat` para compilar mais rápido durante testes.

## Aviso legal

Projeto sem vínculo ou endosso da Electronic Arts. Todos os créditos da engenharia reversa e da engine base vão para o pessoal do [SK8-ENGINE](https://github.com/SK8-ENGINE/skate-3-rust-engine).
