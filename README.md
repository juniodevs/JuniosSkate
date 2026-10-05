# Skate 3 PC (Port Nativo em Rust)

Port nativo de Skate 3 para PC desenvolvido em Rust com a engine Bevy.

Este projeto utiliza como ponto de partida a base técnica e as pesquisas de engenharia reversa do **skate-3-rust-engine** (do grupo SK8-ENGINE). A partir dessa base, o projeto foi reestruturado de forma independente, com uma organização de pastas direta e foco em recursos próprios:
- **Modo Multiplayer P2P Direto:** Conexão direta por IP e porta (LAN, Radmin VPN ou Hamachi), sem depender do cliente da Steam ou de servidores oficiais.
- **Configurações no Menu:** Ajustes de gráficos, taxa de quadros (FPS destravado), resolução e atalho para alternar monitor de FPS (tecla F3).
- **Instalador com Múltiplos Workers:** Extração paralela de mapas que aproveita todos os núcleos do processador, com barra de progresso em porcentagem real.
- **Estrutura Unificada:** Todo o repositório organizado na raiz, sem subpastas aninhadas desnecessárias.

Nenhum arquivo proprietário da EA ou do jogo original está incluído neste repositório. O usuário precisa da sua própria cópia do jogo para gerar os dados locais.

---

## Estrutura do Projeto

A organização de pastas foi simplificada para facilitar a compilação, o modding e a execução:

- `bin/`: Contém os executáveis compilados (`skate3rust.exe`), DLLs e o link para a pasta de dados (`data/`).
- `crates/`: Código-fonte em Rust dividido por responsabilidades:
  - `skate-game`: Executável principal, renderizador Vulkan, menus de pausa, HUD e lógica de jogo.
  - `skate-core`: Simulação de física, sistema Flick-it, animações, detecção de manobras e pontuação.
  - `skate-net`: Protocolo de rede, sincronização de estado dos skatistas e empacotamento de pacotes UDP.
  - `skate-dynamics`: Camada de colisão 3D e integração com a física do cenário.
  - `skate-data`: Decodificadores binários dos formatos do jogo original (.abin, .stategraph, .rwcmset).
- `tools/`: Scripts em Python para conversão dos arquivos originais do Xbox 360 em formatos do port (.skate, .glb, áudio e iluminação).
- `mods/`: Pasta para mods e scripts customizados em Lua.
- `docs/`: Documentação técnica da física, formatos de colisão e arquitetura interna.
- `setup_game.bat`: Script de um clique para abrir o instalador e extrair os arquivos do jogo.
- `PLAY.bat` / `BUILD.bat`: Scripts rápidos para compilar ou rodar o jogo diretamente do terminal.

---

## Como Instalar e Jogar

### 1. Requisitos
- Windows 10 ou 11 (64-bit).
- Controle compatível com XInput (controle de Xbox 360, Xbox One, Series ou equivalente via software). Teclado e mouse funcionam para navegar nos menus, mas o gameplay de skate depende dos dois analógicos.
- Uma cópia do Skate 3 de Xbox 360: pode ser a imagem `.iso` ou a pasta extraída contendo o `default.xex`.

### 2. Extração dos Arquivos (Primeiro Uso)
1. Dê dois cliques em `setup_game.bat` na raiz da pasta.
2. Na janela que abrir, selecione a velocidade de extração desejada na opção de **Workers**. O instalador detecta a quantidade de núcleos da sua CPU (o padrão recomendado é de 4 a 6 workers).
3. Clique em **Selecionar ISO ou default.xex** e aponte para o arquivo da sua cópia do Skate 3.
4. Acompanhe a barra de progresso. O instalador vai extrair a física, animações, skatista e converter todos os distritos da cidade.
5. Quando a mensagem indicar conclusão, feche a janela.

### 3. Jogar
Abra o executável:
```text
bin\skate3rust.exe
```
Ou dê dois cliques em `PLAY.bat`.

---

## Multiplayer P2P

O multiplayer funciona por conexão direta via UDP na porta **31030**, sem necessidade de servidores externos:

- **Para hospedar uma sala:**
  1. No menu principal ou durante o jogo, pressione `Esc` e vá em **Multiplayer**.
  2. Escolha **Host Session**. O jogo ficará escutando conexões na porta 31030.
  3. Passe o seu IP para os seus amigos (o IP local da rede ou o IP do Radmin VPN / Hamachi).

- **Para entrar na sala de um amigo:**
  1. Abra o menu com `Esc` e selecione **Multiplayer**.
  2. No campo de conexão, digite o IP e porta do anfitrião (exemplo: `25.42.12.99:31030` ou `192.168.1.15:31030`).
  3. Clique em **Join Session**.

- **Tela Dividida (Splitscreen Local até 4 Jogadores):**
  1. Aperte `Esc` e selecione **Multiplayer**.
  2. Vá em **Tela Dividida (Local)**.
  3. Escolha o número de jogadores (1 a 4).
  4. Para 2 jogadores, escolha entre corte vertical ou horizontal.
  5. Defina o controle de cada tela (Controles 1 a 4 via XInput ou Teclado).

---

## Controles e Atalhos

- **Analógico Esquerdo:** Movimentação e direção do corpo do skatista.
- **Analógico Direito:** Flick-it (preparação e execução das manobras).
- **Gatilhos (LT / RT):** Grabs com a mão esquerda ou direita.
- **Botões A / X:** Remada regular e goofy.
- **Botão Y:** Subir e descer do skate (modo a pé).
- **LB + D-Pad Baixo:** Define o Checkpoint / Session Marker individual daquela tela.
- **LB + D-Pad Cima (ou LB + Back/Select):** Retorna imediatamente ao seu Checkpoint individual.
- **Start (no controle):** No Splitscreen, cada jogador aperta **Start** para trocar na hora o visual/skin do seu skatista (cicla entre o Skatista Padrão e mais de 30 Pro Skaters e personagens especiais como Meat Man, Coach Frank, Danny Way, Isaac Clarke, etc.).
- **Back / Select (ou Esc):** Abre e fecha o menu de opções / pausa durante a partida.
- **Teclado:**
  - `C` ou `1`: Define checkpoint.
  - `V` ou `2`: Retorna ao checkpoint.
  - `Enter`, `P` ou `F4`: Troca o visual do skatista na hora.
  - `Esc`: Abre o menu de pausa.
- **F3:** Liga ou desliga o contador de FPS no canto da tela.

---

## Compilação a partir do Código-Fonte

Se você quiser compilar o projeto do zero:

1. Instale o [Rust](https://rustup.rs/) com a toolchain MSVC do Visual Studio (C++ Build Tools).
2. Instale o LLVM no caminho padrão do Windows.
3. Execute no terminal:
   ```cmd
   cargo build --release -p skate-game
   ```
4. O binário final será gerado em `target\release\skate3rust.exe`. Copie-o para a pasta `bin\` caso queira substituir a versão de distribuição.

---

## Licença e Aviso Legal

Este é um projeto não oficial mantido por entusiastas da comunidade e não tem qualquer afiliação ou endosso da Electronic Arts ou de suas subsidiárias.

Nenhum asset comercial (texturas, mapas, geometrias ou áudios) é distribuído com este código. Todas as conversões de assets são executadas localmente pelo próprio usuário a partir de sua cópia legitimamente adquirida do jogo.
