<div align="center">

<img src="../assets/cesvy.png" width="96" alt="">

# Cesvy

Un gestor de portapapeles ligero y bonito para Windows, con vista previa, búsqueda y pegado en orden.

[![Release](https://img.shields.io/github/v/release/adrielfig/Cesvy?color=7aa2f7)](https://github.com/adrielfig/Cesvy/releases/latest)
![Windows](https://img.shields.io/badge/Windows-x64%20%7C%20x86%20%7C%20ARM64-3b6ea8)
[![License: MIT](https://img.shields.io/badge/license-MIT-4c9a6a)](../LICENSE)

<a href="../README.md">English</a> · <a href="README.de.md">Deutsch</a> · <b>Español</b> · <a href="README.fr.md">Français</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a>

<img src="../assets/preview/es.png" width="820" alt="La ventana de Cesvy">

**[Descargar](https://github.com/adrielfig/Cesvy/releases/latest)**

</div>

## Características

- **Todo lo que copias.** Texto con su formato, enlaces, imágenes y archivos, con búsqueda y elementos fijados. Tú eliges cuántos guarda, hasta 10.000.
- **Tú decides qué se queda.** Elimina los elementos antiguos tras unos días, ignora los programas que elijas o haz una pausa. Los elementos fijados siempre se quedan. También eliges el tamaño máximo de un texto o una imagen.
- **Vista previa con la barra espaciadora.** Páginas de PDF, imágenes, vídeos, canciones que puedes escuchar, código, Markdown, carpetas y el icono de cualquier otro archivo, con su nombre, ruta, tamaño, fechas y lo demás que se sepa, como la duración, las dimensiones o el autor.
- **Pegar en orden.** Pon varios elementos en cola y pega el siguiente cada vez que pulses un atajo. O deja que todo lo que copies entre en la cola.
- **Windows+V.** Cesvy puede ocupar el lugar del historial del portapapeles de Windows.
- **A tu gusto.** Seis temas, cuatro modos, de Mínimo a Completo, cualquier tamaño del 75 % al 200 %, tus propios atajos y una ventana que se abre en el ratón, en el centro, en cualquier borde o donde la dejaste.
- **Cifrado.** El historial se queda en tu PC y solo tu usuario de Windows puede abrirlo. Con una contraseña, solo se abre después de escribirla.
- **Exportar e importar.** Guarda el historial como archivos normales de texto e imagen, o como un solo archivo con contraseña, para tener una copia o llevarlo a otro PC.
- **Ligero.** Un programa pequeño, sin nada que instalar. No hace nada hasta que copias algo o pulsas un atajo. Solo se conecta a internet para buscar una versión nueva, una vez al día o cuando pulsas el botón.
- **Siempre al día.** Cesvy instala las versiones nuevas por sí mismo, comprueba que llegaron completas y las abre cuando no lo estás usando. Puedes desactivarlo en los ajustes.
- **Nunca tus contraseñas.** Lo que viene de gestores de contraseñas y autenticadores no se muestra ni se guarda, y no hay ningún ajuste para cambiarlo. Ctrl+V lo sigue pegando.
- **8 idiomas.** Inglés, alemán, español, francés, portugués, chino, japonés y coreano.

<img src="../assets/themes.png" width="820" alt="Los seis temas">

## Primeros pasos

1. Descarga la [última versión](https://github.com/adrielfig/Cesvy/releases/latest) y ponla en una carpeta propia: `Cesvy.exe` para la mayoría de los PC, `Cesvy-x86.exe` para Windows de 32 bits o `Cesvy-arm64.exe` para PC con procesador ARM, como Snapdragon.
2. Ábrelo. Una pequeña configuración pregunta el tema, el tamaño del historial, la contraseña y más. Su icono aparece en la bandeja del sistema, junto al reloj.
3. Pulsa **Ctrl+Alt+V**, elige un elemento y pulsa Enter.

<img src="../assets/setup/es.png" width="820" alt="La configuración de Cesvy en tres pasos">

Hecho para Windows 10 y 11. Las versiones x64 y x86 se probaron en Windows 10, y la de ARM64 solo con pruebas automáticas. El programa no está firmado, así que Windows puede mostrar un aviso la primera vez. Los ajustes están en `cesvy.ini` y el historial en la carpeta `history`, junto al programa. El límite de tamaño de un texto o una imagen llega a 500 MB, o a 64 MB en la versión x86.

## Teclas

| Tecla | Qué hace |
| --- | --- |
| `Ctrl+Alt+V` | Abrir Cesvy |
| `Ctrl+Alt+B` | Pegar el siguiente elemento de la cola |
| `Enter`, `Shift+Enter` | Pegar, o pegar sin formato |
| `Space` | Vista previa |
| `Ctrl+Enter`, `Ctrl+Click` | Añadir a la cola o quitar |
| `Ctrl+1` … `Ctrl+9` | Pegar uno de los nueve primeros elementos |
| `Ctrl+P`, `Delete` | Fijar, o eliminar |
| `Tab` | Cambiar de pestaña |
| `Ctrl+,` | Ajustes |

## Cómo se reconocen las contraseñas

- La aplicación que copió, el título de su ventana o el sitio es un gestor de contraseñas o autenticador conocido, como Bitwarden, 1Password, KeePass o Authy.
- La copia vino de una extensión o de una página del propio navegador. Chrome, Edge, Brave y otros dicen de dónde viene una copia. Esto excluye todas las extensiones, porque nada indica cuáles guardan contraseñas. En Vivaldi, cuya propia ventana cuenta como extensión, de la barra de direcciones y los ajustes solo se guardan direcciones.
- La propia aplicación marcó la copia como privada.
- El navegador no dice la página, como Firefox, y el texto parece una contraseña generada o un código de acceso. Es una suposición: puede excluir otros textos y no detecta una contraseña hecha de palabras comunes.

Una contraseña copiada de cualquier otro lugar, como un archivo de texto, se guarda como cualquier texto.

## Cómo se protege el historial

- Cada elemento se cifra con AES-256-GCM. La clave es aleatoria, y Windows la guarda solo para tu usuario, junto con un secreto de Cesvy.
- Sin contraseña, esto detiene a otros usuarios, otros equipos y los programas que solo piden a Windows que abra los archivos. Un programa de tu propio usuario hecho para leer Cesvy aún podría hacerlo. Con una contraseña, los archivos no se abren sin ella. Mientras Cesvy está abierto y desbloqueado, la clave está en su memoria.
- Un archivo solo sustituye al anterior cuando está completo en el disco. La clave y los ajustes tienen una segunda copia.
- Una contraseña olvidada no se puede recuperar. Para empezar de nuevo, cierra Cesvy y elimina la carpeta `history`.
- Tras reinstalar Windows, o en otro PC, la carpeta `history` no se abre. Antes, expórtala a un archivo protegido.

## Windows+V

En los ajustes, pulsa el botón de «Abrir Cesvy» y luego Windows+V. Cesvy pide a Windows, en el registro de tu usuario, que deje libre Windows+V, y reinicia la barra de tareas y las carpetas abiertas. Si eliges otras teclas, vuelve a ser de Windows. Hazlo antes de borrar Cesvy, o Windows+V no hará nada.

## Consumo

| Estado | CPU (un núcleo) | Memoria privada | Working set |
| --- | ---: | ---: | ---: |
| En espera, antes de abrirlo | 0.000% | 1.7 MB | 0.1 MB |
| En espera, después de abrirlo y cerrarlo | 0.000% | 4.7 MB | 1.2 MB |

Versión 1.0.0, medida durante 10 segundos en cada estado en un Intel Core i5-2400 con Windows 10. Las vistas previas de archivos pueden dejar hasta unos 10 MB en uso. Buscar una versión nueva deja en uso unos 2,5 MB más. Para medir el tuyo, usa PowerShell 7:

```powershell
.\scripts\benchmark.ps1
```

## Compilar

Necesitas [Rust](https://rustup.rs) 1.95 o posterior y las herramientas de C++ de Visual Studio.

```powershell
git clone https://github.com/adrielfig/Cesvy.git
cd Cesvy
cargo test
cargo build --release
```

El programa se crea en `target\release\cesvy.exe`. Para añadir un idioma, edita `src/i18n.rs`; para un tema, `src/theme.rs`. El compilador señala lo que falte.

## Licencia

[MIT](../LICENSE): úsalo, cámbialo, compártelo y véndelo libremente, conservando el aviso de copyright.
