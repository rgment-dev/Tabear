# Interceptar enlaces

Algunas aplicaciones abren los enlaces en un navegador propio, dentro de su ventana. Así el enlace nunca llega a TaBear ni a tu navegador. Con **Interceptar enlaces** haces clic como siempre y se abre TaBear.

Está en Windows y en macOS, y viene apagado. Lo enciendes en **Ajustes › Predeterminadas**, con el interruptor o con **Elegir apps…**

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/rgment-dev/Tabear/main/resources/assets/screenshots/settings-intercept-es-dark.png"/>
    <img src="https://raw.githubusercontent.com/rgment-dev/Tabear/main/resources/assets/screenshots/settings-intercept-es-light.png" alt="La ventana Interceptar enlaces: arriba el interruptor, y debajo las apps de este equipo y las personalizadas, cada una con su casilla"/>
  </picture>
</p>

## En Mac, falta un permiso

Al encenderlo, macOS te pide el permiso de **Accesibilidad**: sin él, TaBear no puede ver en qué enlace haces clic.

1. Presiona **Abrir Ajustes del Sistema**, en el aviso de macOS o en el de TaBear.
2. En **Privacidad y seguridad › Accesibilidad**, activa **TaBear**.

No hace falta reiniciar nada: el aviso de TaBear se va solo. Si un día quitas el permiso, el aviso vuelve y cada app abre sus enlaces como antes.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/rgment-dev/Tabear/main/resources/assets/screenshots/settings-intercept-permission-es-dark.png"/>
    <img src="https://raw.githubusercontent.com/rgment-dev/Tabear/main/resources/assets/screenshots/settings-intercept-permission-es-light.png" alt="La ventana Interceptar enlaces en un Mac, encendida, con el aviso «Falta un permiso» y el botón Abrir Ajustes del Sistema"/>
  </picture>
</p>

## Elige tus apps

- **En este equipo**: las que tienes y TaBear sabe interceptar. Al lado de cada una, cuántos enlaces ha recibido TaBear de ella.
- **Personalizados**: una app que falta en la lista. **Agregar** te la pide.
- **No instaladas**: puedes dejarlas marcadas para cuando las instales.

Una app nueva en la lista siempre llega apagada. Si una que ya marcaste cambia y TaBear tendría que mirar en más sitios de ella, sale como **Por confirmar** y no se intercepta hasta que la marques otra vez.

## Agregar una app

Ábrela primero: al guardar, TaBear mira su ventana una vez para reconocerla. Luego elige qué enlaces quieres:

| Opción | Qué enlaces van a TaBear | Ejemplo |
| :-- | :-- | :-- |
| **Todos** | Todos los de esa app | |
| **Con comodín** | Los que encajan enteros con el patrón, donde `*` es cualquier texto | `*.miempresa.com/*` |
| **Regex** | Los que contienen lo que describe la expresión regular | `^https://(wiki\|docs)\.miempresa\.com` |

Pega un enlace debajo del patrón y verás al momento si va a TaBear o se queda en la app.

Si no se puede agregar, el formulario dice por qué:

| Motivo | Qué hacer |
| :-- | :-- |
| La app está cerrada, minimizada o detrás de otra | Ábrela, deja su ventana a la vista y guarda de nuevo |
| Está abierta como administrador, en Windows | Ciérrala y ábrela de forma normal |
| Falta el permiso de Accesibilidad, en Mac | Actívalo y guarda de nuevo |
| TaBear no reconoce su ventana | Esa app no se puede interceptar |
| Es un navegador, un gestor de contraseñas o un escritorio remoto | TaBear nunca mira ahí |

## En una terminal

También sirve en la terminal de una app marcada, como la de Orca. Haz clic en un enlace y sale a tu navegador predeterminado: si es TaBear, se abre TaBear.

TaBear no lee la terminal, así que no sabe a dónde va cada enlace. Por eso salen todos, también los de `localhost`, y la terminal sigue como siempre en las apps con **Con comodín** o **Regex**. En Orca ya no sale el menú del enlace, y la ruta de un archivo se abre directo.

## ¿Y las reglas?

Son cosas distintas. Aquí eliges en qué apps TaBear recibe tus clics. En [[Reglas]] eliges con qué navegador se abre cada enlace.

## Lo que sigue igual

- Arrastrar un enlace, seleccionar texto y el clic derecho.
- `Ctrl`, `Shift` o `Alt` + clic, y en Mac también `⌘` + clic: hacen lo que la aplicación diga.
- En Mac, el primer clic en una ventana que está detrás: solo la trae al frente.
- Los enlaces a tu propio equipo, como `localhost`, y los del propio sitio de la app.
- Las páginas que ya están abiertas dentro de la aplicación, y las que abre su agente.

## Si algo te molesta

- **Una pausa**: clic derecho en el ícono de la bandeja, o de la barra de menús en Mac › **Pausar Interceptar enlaces**. Dura hasta que la quites, ocultes el ícono o reinicies TaBear. Con el ícono oculto, apaga **Interceptar enlaces** en **Ajustes › Predeterminadas**.
- **Una app lenta**: si no responde a tiempo a varios clics seguidos, TaBear la suelta y te avisa. Vuelve a abrir sus propios enlaces. Para probar otra vez, pon la pausa y quítala.

## Lo que no puede interceptar

- Los enlaces que tocas con el dedo o con un lápiz.
- Las aplicaciones abiertas como administrador, en Windows.
- En Mac, a veces, los primeros clics en una app recién abierta. Al poco rato ya llegan a TaBear.
- Los enlaces que Windows manda directo a Edge. Consulta [[Solución de problemas|Solución-de-problemas#teams-u-outlook-abren-edge]].

## Tu privacidad

TaBear solo lee enlaces en las apps que marcaste, y solo cuando haces clic. No los guarda, y lo que hay en una terminal no lo lee. El detalle está en [Privacidad](Privacidad#interceptar-enlaces).
