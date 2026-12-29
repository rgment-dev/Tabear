# Interceptar enlaces

Algunas aplicaciones abren los enlaces en un navegador propio, dentro de su ventana. Así el enlace nunca llega a TaBear ni a tu navegador. Con **Interceptar enlaces** haces clic como siempre y se abre TaBear.

Por ahora solo está en Windows, y viene apagado. Lo enciendes en **Ajustes › Predeterminadas**, con el interruptor o con **Elegir apps…**

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/rgment-dev/Tabear/main/resources/assets/screenshots/settings-intercept-es-dark.png"/>
    <img src="https://raw.githubusercontent.com/rgment-dev/Tabear/main/resources/assets/screenshots/settings-intercept-es-light.png" alt="La ventana Interceptar enlaces: arriba el interruptor, y debajo las apps de este equipo y las personalizadas, cada una con su casilla"/>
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
| Está abierta como administrador | Ciérrala y ábrela de forma normal |
| TaBear no reconoce su ventana | Esa app no se puede interceptar |
| Es un navegador, un gestor de contraseñas o un escritorio remoto | TaBear nunca mira ahí |

## ¿Y las reglas?

Son cosas distintas. Aquí eliges en qué apps TaBear recibe tus clics. En [[Reglas]] eliges con qué navegador se abre cada enlace.

## Lo que sigue igual

- Arrastrar un enlace, seleccionar texto y el clic derecho.
- `Ctrl`, `Shift` o `Alt` + clic: hacen lo que la aplicación diga.
- Los enlaces a tu propio equipo, como `localhost`, y los del propio sitio de la app.
- Las páginas que ya están abiertas dentro de la aplicación, y las que abre su agente.

## Si algo te molesta

- **Una pausa**: clic derecho en el ícono de la bandeja › **Pausar Interceptar enlaces**. Dura hasta que la quites o reinicies TaBear.
- **Una app lenta**: si no responde a tiempo a varios clics seguidos, TaBear la suelta y te avisa. Vuelve a abrir sus propios enlaces. Para probar otra vez, pon la pausa y quítala.

## Lo que no puede interceptar

- Los enlaces dentro de una terminal.
- Los enlaces que tocas con el dedo o con un lápiz.
- Las aplicaciones abiertas como administrador.
- Los enlaces que Windows manda directo a Edge. Consulta [[Solución de problemas|Solución-de-problemas#teams-u-outlook-abren-edge]].

## Tu privacidad

TaBear solo lee enlaces en las apps que marcaste, y solo cuando haces clic. No los guarda. El detalle está en [Privacidad](Privacidad#interceptar-enlaces).
