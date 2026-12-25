<div align="center">

<img src="../assets/cesvy.png" width="96" alt="">

# Cesvy

Um gerenciador de área de transferência leve e bonito para Windows, com preview, busca e colagem em ordem.

[![Release](https://img.shields.io/github/v/release/adrielfig/Cesvy?color=7aa2f7)](https://github.com/adrielfig/Cesvy/releases/latest)
![Windows](https://img.shields.io/badge/Windows-x64%20%7C%20x86%20%7C%20ARM64-3b6ea8)
[![License: MIT](https://img.shields.io/badge/license-MIT-4c9a6a)](../LICENSE)

<a href="../README.md">English</a> · <a href="README.de.md">Deutsch</a> · <a href="README.es.md">Español</a> · <a href="README.fr.md">Français</a> · <b>Português (Brasil)</b> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a>

<img src="../assets/preview/pt-BR.png" width="820" alt="A janela do Cesvy">

**[Baixar](https://github.com/adrielfig/Cesvy/releases/latest)**

</div>

## Recursos

- **Tudo o que você copia.** Texto com a formatação, links, imagens e arquivos, com busca e itens fixados. Você escolhe quantos ele guarda, até 10.000.
- **Você decide o que fica.** Exclua itens antigos depois de alguns dias, ignore os programas que escolher ou pause por um tempo. Os itens fixados sempre ficam. Você também escolhe o tamanho máximo de um texto ou de uma imagem.
- **Preview com a barra de espaço.** Páginas de PDF, imagens, vídeos, músicas que você pode ouvir, código, Markdown, pastas e o ícone de qualquer outro arquivo, com nome, caminho, tamanho, datas e o que mais se souber, como duração, dimensões ou autor.
- **Colar em ordem.** Ponha vários itens na fila e cole o próximo a cada toque em um atalho. Ou deixe tudo o que copiar entrar na fila.
- **Windows+V.** O Cesvy pode assumir o lugar do histórico de cópias do Windows.
- **Do seu jeito.** Seis temas, quatro modos, do Mínimo ao Completo, qualquer tamanho de 75% a 200%, seus próprios atalhos e uma janela que abre no mouse, no centro, em qualquer borda ou onde você a deixou.
- **Criptografado.** O histórico fica no seu PC, e só o seu usuário do Windows consegue abrir. Com uma senha, ele só abre depois que você digitar.
- **Exportar e importar.** Salve o histórico como arquivos comuns de texto e imagem, ou como um único arquivo com senha, para ter uma cópia de segurança ou levar para outro PC.
- **Leve.** Um programa pequeno, sem nada para instalar. Ele não faz nada até você copiar algo ou apertar um atalho. Ele só acessa a internet para procurar uma versão nova, uma vez por dia ou quando você aperta o botão.
- **Sempre atualizado.** O Cesvy instala as versões novas sozinho, confere se chegaram inteiras e as abre quando você não está usando. Dá para desligar isso nas configurações.
- **Nunca suas senhas.** O que vem de gerenciadores de senhas e autenticadores não aparece nem é salvo, e não existe opção para mudar isso. O Ctrl+V continua colando.
- **8 línguas.** Inglês, alemão, espanhol, francês, português, chinês, japonês e coreano.

<img src="../assets/themes.png" width="820" alt="Os seis temas">

## Primeiros passos

1. Baixe a [última versão](https://github.com/adrielfig/Cesvy/releases/latest) e coloque em uma pasta só dela: `Cesvy.exe` para a maioria dos PCs, `Cesvy-x86.exe` para Windows de 32 bits ou `Cesvy-arm64.exe` para PCs com processador ARM, como o Snapdragon.
2. Abra. Uma pequena tela pergunta o tema, o tamanho do histórico, a senha e outras opções. O ícone aparece na bandeja do sistema, ao lado do relógio.
3. Pressione **Ctrl+Alt+V**, escolha um item e aperte Enter.

<img src="../assets/setup/pt-BR.png" width="820" alt="A configuração do Cesvy em três passos">

Feito para Windows 10 e 11. As versões x64 e x86 foram testadas no Windows 10, e a ARM64 só com testes automáticos. O programa não é assinado, então o Windows pode mostrar um aviso na primeira vez. As configurações ficam em `cesvy.ini` e o histórico na pasta `history`, ao lado do programa. O limite de tamanho de um texto ou de uma imagem vai até 500 MB, ou 64 MB na versão x86.

## Teclas

| Tecla | O que faz |
| --- | --- |
| `Ctrl+Alt+V` | Abrir o Cesvy |
| `Ctrl+Alt+B` | Colar o próximo item da fila |
| `Enter`, `Shift+Enter` | Colar, ou colar sem formatação |
| `Space` | Preview |
| `Ctrl+Enter`, `Ctrl+Click` | Pôr na fila ou tirar |
| `Ctrl+1` … `Ctrl+9` | Colar um dos nove primeiros itens |
| `Ctrl+P`, `Delete` | Fixar, ou excluir |
| `Tab` | Mudar de aba |
| `Ctrl+,` | Configurações |

## Como as senhas são reconhecidas

- O programa que copiou, o título da janela ou o site é um gerenciador de senhas ou autenticador conhecido, como Bitwarden, 1Password, KeePass ou Authy.
- A cópia veio de uma extensão ou de uma página do próprio navegador. Chrome, Edge, Brave e outros informam de onde veio a cópia. Isso deixa todas as extensões de fora, porque nada diz quais guardam senhas. No Vivaldi, em que a própria janela conta como extensão, só endereços são guardados da barra de endereço e das configurações.
- O próprio programa marcou a cópia como privada.
- O navegador não informa a página, como o Firefox, e o texto parece uma senha gerada ou um código de acesso. É um palpite: pode deixar outros textos de fora e não percebe uma senha feita de palavras comuns.

Uma senha copiada de qualquer outro lugar, como um arquivo de texto, é guardada como um texto comum.

## Como o histórico é protegido

- Cada item é criptografado com AES-256-GCM. A chave é aleatória, e o Windows a guarda só para o seu usuário, junto com um segredo do Cesvy.
- Sem senha, isso barra outros usuários, outros computadores e programas que só pedem ao Windows para abrir os arquivos. Um programa do seu próprio usuário, feito para ler o Cesvy, ainda conseguiria. Com uma senha, os arquivos não abrem sem ela. Enquanto o Cesvy está aberto e desbloqueado, a chave fica na memória dele.
- Um arquivo só toma o lugar do antigo quando está inteiro no disco. A chave e as configurações têm uma segunda cópia.
- Uma senha esquecida não pode ser recuperada. Para começar de novo, feche o Cesvy e exclua a pasta `history`.
- Depois de reinstalar o Windows, ou em outro PC, a pasta `history` não abre. Antes disso, exporte para um arquivo protegido.

## Windows+V

Nas configurações, aperte o botão de “Abrir o Cesvy” e depois Windows+V. O Cesvy pede ao Windows, no registro do seu usuário, que deixe o Windows+V livre, e reinicia a barra de tarefas e as pastas abertas. Ao escolher outras teclas, ele volta a ser do Windows. Faça isso antes de apagar o Cesvy, ou o Windows+V não fará nada.

## Consumo

| Estado | CPU (um núcleo) | Memória privada | Working set |
| --- | ---: | ---: | ---: |
| Em espera, antes de abrir | 0.000% | 1.7 MB | 0.1 MB |
| Em espera, depois de abrir e fechar | 0.000% | 4.7 MB | 1.2 MB |

Versão 1.0.0, medida por 10 segundos em cada estado em um Intel Core i5-2400 com Windows 10. Previews de arquivos podem deixar até cerca de 10 MB em uso. Procurar uma versão nova deixa cerca de 2,5 MB a mais em uso. Para medir o seu, use o PowerShell 7:

```powershell
.\scripts\benchmark.ps1
```

## Compilar

Você precisa do [Rust](https://rustup.rs) 1.95 ou mais novo e das ferramentas de C++ do Visual Studio.

```powershell
git clone https://github.com/adrielfig/Cesvy.git
cd Cesvy
cargo test
cargo build --release
```

O programa é criado em `target\release\cesvy.exe`. Para adicionar uma língua, edite `src/i18n.rs`; para um tema, `src/theme.rs`. O compilador aponta o que faltar.

## Licença

[MIT](../LICENSE): use, mude, compartilhe e venda à vontade, mantendo o aviso de copyright.
