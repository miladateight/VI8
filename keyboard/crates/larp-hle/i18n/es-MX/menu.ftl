### The mod's menu (F2) in Spanish of Latin America. The # notes, and what each line is, are in ../en/menu.ftl.
### No one who speaks it has checked it yet.
### It has only what is said otherwise than in Spain: the rest comes from ../es-ES/menu.ftl.

## Titles

language-name = Español (Latinoamérica)
title-menu = TECLADO Y MOUSE
title-phone = CELULAR TÁCTIL
title-changes = TECLADO Y MOUSE: TECLAS CAMBIADAS

## Tabs

tab-mouse = MOUSE / CÁMARA
tab-steering = MANEJO

## Categories of the key bindings: the headings in the list, in capitals there

section-car = Autos / motos / bicis / barcos
section-phone = Celular
section-lab = LAB

## The buttons above the list, one for each category

chip-car = Auto / Moto / Barco
chip-phone = Celular
chip-lab = LAB

## Rows: General

bind-gadgets = Binoculares / linterna / caña de pescar
bind-glasses = Ponerse / quitarse los lentes
bind-shop-up = Estilo anterior  (tatuajes, barbería)
bind-shop-down = Estilo siguiente  (tatuajes, barbería)

## Rows: On foot

bind-middle-finger-foot = Dedo medio  (apuntando a alguien)

## Rows: Combat

bind-tag-target = Marcar objetivo

## Rows: Vehicle general

bind-mouse-steer = Manejar con el mouse  (mantener)

## Rows: Cars / bikes / boats

bind-lean-forward = Inclinarse hacia adelante
bind-middle-finger = Dedo medio
bind-horn = Bocina
bind-blinker-left = Direccional izquierda
bind-blinker-right = Direccional derecha
bind-high-beam = Luces altas

## Rows: Aircraft (planes and helicopters)

bind-pitch-forward = Bajar la nariz
bind-pitch-back = Subir la nariz

## Rows: Cellphone

bind-phone = Usar el celular
bind-phone-mouse = Usar con el mouse  (mantener / clic)
bind-photo-zoom-in = Acercar
bind-photo-zoom-out = Alejar
bind-photo-filter-left = Filtro anterior
bind-photo-filter-right = Filtro siguiente
bind-phone-up = Celular: arriba
bind-phone-down = Celular: abajo / TV: bajar volumen
bind-phone-left = Celular: izquierda
bind-phone-right = Celular: derecha

## The list of keys

list-no-file = No se pudieron leer las teclas.
reset-all-again = Presiona otra vez para restablecer todo

## Help at the bottom for what the mouse is on

help-keys = Haz clic en una tecla y presiona la nueva. El + añade una segunda.

## What the menu says at the bottom after a change

note-all-to-default = Todas las teclas predeterminadas se restablecieron.
note-file-changed = El archivo de teclas cambió mientras tanto; no se guardó nada.
note-not-saved = No se guardó: { $error }
note-mouse-sensitivity = Sensibilidad del mouse: { $value }.
note-weapon-aim-follows = Sensibilidad al apuntar: sigue la del mouse.
note-scope-follows = Sensibilidad con zoom: sigue la del mouse.
note-phone-step = Distancia por paso en el celular: { $value }.
note-phone-opacity = Opacidad del punto en el celular: { $value }.
note-steer-car = Dirección de los autos: { $value }.

## Settings: headings

group-phone = CELULAR
group-cars = AUTOS

## Settings: what is chosen from

choice-mouse-camera = Cámara  (mantener: manejar)
bar-walk = Caminar

## Settings: the name of each

set-mouse = Sensibilidad del mouse
set-mouse-base = Sensibilidad base del mouse
set-scope-about = Miras, visores y binoculares. Restabl.: sigue la sensibilidad del mouse.
set-phone-step = Celular: distancia por paso
set-phone-speed = Celular: velocidad del punto
set-phone-speed-about = Cuánto hay que mover el mouse. Más bajo = más rápido.
set-dot-opacity = Celular: opacidad del punto
set-dot-color = Celular: color del punto
set-dot-color-about = Tu dedo en el celular. (bindings.ini admite cualquier color hexadecimal)
set-phone-mouse = Celular con el mouse
set-phone-mouse-about = Táctil: el mouse es tu dedo. Trackball: mantén su tecla y mueve.
set-invert-about = Empujar el mouse hacia adelante hace mirar hacia abajo.
set-toggle-aim-about = Presiona una vez para apuntar y otra para dejarlo. En el juego, deja Aiming en Hold.
set-toggle-interact-about = Presiona una vez para fijar a alguien y otra para soltarlo. Deja Interact en Hold.
choice-walk = Caminar
choice-walk-jog = Caminar, trotar
choice-walk-jog-sprint = Caminar, trotar, esprintar
set-hand-toggle-about = Presiona una vez para tomarse de la mano y otra para soltarse.
set-car-mouse = Mouse en autos
set-car-mouse-about = Lo que hace el mouse solo; su tecla está en la pestaña Teclas. La cámara te sigue.
set-car-speed = Auto: sensibilidad de la dirección
set-car-returns = Auto: la cámara vuelve atrás
set-boat-mouse = Mouse en barcos
set-bike-mouse = Mouse en motos y bicis
set-bike-lean = Moto y bici: inclinarse con el mouse
set-bike-lean-about = Tira para ir hacia atrás, empuja para ir hacia adelante. La postura se mantiene.
set-plane-mouse = Mouse en aviones
set-plane-axes = Avión: mouse a izquierda y derecha
set-plane-axes-about = El alabeo inclina las alas, la guiñada gira la nariz.
set-helicopter-mouse = Mouse en helicópteros
set-helicopter-axes = Helicóptero: mouse a izquierda y derecha
set-helicopter-axes-about = El alabeo lo inclina hacia un lado, la guiñada gira la nariz.
set-vehicle-mouse-about = Lo que hace el mouse solo; al mantener la tecla hace lo otro.
set-vehicle-speed-about = La velocidad a la que dirige el mouse. Por defecto, 50 %.
set-vehicle-returns-about = Tras 3 s sin mover el mouse, como en GTA 5. Con control: siempre.
set-aircraft-invert-about = Sí: empujar el mouse hacia adelante sube la nariz. No: la baja.

## The LAB tab

set-analog-about = WASD según la pulsación: caminar, acelerar, frenar, girar. Necesita abiv1.dll.

## The page that asks about default keys an update changed

changes-title = { $count ->
    [one] Esta actualización cambió una tecla predeterminada
   *[other] Esta actualización cambió { $count } teclas predeterminadas
}
changes-intro = Elige en cada caso si usas la nueva o te quedas con la tuya. Nada cambia hasta que presiones Aplicar.
changes-not-saved = No se guardó: { $error }. La pregunta volverá en el próximo inicio.
changes-native-off = No se guardó: el teclado y el mouse del mod están desactivados.

## Defaults that an update changed

change-vehicle-menu-why = Estaba en Y porque compartía ajuste con la radio a pie, donde Q sirve para ponerse a cubierto. Ahora los ajustes van por separado y Q queda más a mano al manejar.
change-aircraft-guns-why = Pasan a Space para que puedas disparar mientras mantienes el botón izquierdo del mouse, que dirige aviones y helicópteros.
change-vehicle-duck-why = No tenía tecla. Mantén X en un auto para agacharte en el asiento, como en GTA 5 para PC.
change-vehicle-eat-why = El juego unía cubrirse y comer. Ahora tienen teclas separadas. En auto, Q también abre los ajustes y no dejaba comer seguido, así que ahí se come con Y. A pie, ambos siguen en Q. Pon comer en Y para cubrirte mientras comes o fumas.
change-hand-swap-why = A pie, la rueda del mouse ahora regula lo rápido que vas. Para cambiar los objetos de mano, mantén el botón central del mouse y gira la rueda hacia abajo.

## The warning page: settings of the game that break the mod

warning-game = { $count ->
    [one] 1 ajuste del juego no está en su valor por defecto y afectará los controles
   *[other] { $count } ajustes del juego no están en su valor por defecto y afectarán los controles
}
warning-analog-help = No se encontró abiv1.dll, así que las teclas funcionan como teclas normales. Instala Universal Analog Plugin (github.com/AnalogSense/universal-analog-plugin) en C:\Program Files\WootingAnalogPlugins, o pon su abiv1.dll junto a native_input.dll, y reinicia. O desactívalo en F2 > LAB.
set-profile-keys-about = Presiona la tecla en el juego para pasar a ese perfil.
profile-key-add = Agregar una tecla para pasar a { $name }
profile-key-add-none = Agregar una tecla de cambio
profile-key-press = Presiona...
help-profile-key = Presiona la tecla para { $name }. Esc cancela.
note-profile-key-own = { $key } es una tecla del propio mod. Presiona otra.
note-profile-key-taken = { $key } ya pasa a { $name }. Presiona otra.

## The trigger simulator

trigger-help-what-text = Sustituye los gatillos de un control (LT y RT), manejados a mano. Úsalo cuando un minijuego pide un gatillo a medio presionar, llenarlo despacio o presionarlo muy rápido, y el mod aún no admite ese minijuego. Ajústalo en pausa, quita la pausa y juega el minijuego con él.
trigger-help-open-text = Shift+F2 (Shift más la tecla del menú) lo abre y lo cierra. En el menú F2 también lo abre el botón «¿Atasco? SIMULADOR DE GATILLOS», arriba a la derecha.
    Con el juego en pausa puedes hacer clic en el simulador. Para hacerlo mientras el juego corre, usa la tecla de tu lanzador que suelta el mouse.
    En cualquier lugar fuera del simulador, el mouse sigue siendo del juego.
trigger-help-keys-text = La tecla de arriba a la derecha de cada lado maneja ese gatillo: al principio, los botones izquierdo y derecho del mouse.
    • Haz clic en una tecla y presiona la nueva (Esc cancela).
    • Clic derecho en una tecla, o la X de al lado, para quitarla.
    • La flecha redonda pone la predeterminada.
    Mientras el simulador está abierto, la tecla de un gatillo marcado solo maneja ese gatillo: el juego ya no la ve. Un gatillo sin marcar devuelve su tecla al juego. Cierra el simulador para recuperar todos tus clics.
trigger-help-ring-text = • El número grande dice cuánto está presionado el gatillo ahora mismo.
    • La banda rosa es su margen: el gatillo nunca sale de él. Arrastra los dos tiradores del borde exterior para ajustarlo (hueco = abajo, relleno = arriba).
    • La marca blanca es donde lo sujeta Punto. Haz clic o arrastra en el anillo para moverla. La rueda sobre el anillo la mueve un 1 % cada vez (5 % con Shift).
trigger-help-pin-text = Mantener la tecla lleva el gatillo a la marca blanca; soltarla lo baja al fondo del margen.
    Ejemplo: el auto de Wyatt junto al motel pide el acelerador dentro de una zona rosa, más o menos a un tercio. Pon la marca en 30 % y mantén el botón izquierdo. Si la aguja se pasa, pon la pausa y baja la marca un poco.
    En el juego, la rueda mueve la marca (Shift: 5 %) sin necesidad de pausa. Esas teclas se cambian en el menú F2 (Simulador de gatillos: más presión, menos presión, pasos grandes); la línea bajo los modos muestra las que hay.
trigger-help-depth-text = Mantén la tecla y mueve el mouse hacia arriba para apretar más el gatillo, hacia abajo para aflojar. La posición se conserva entre pulsaciones.
    El recorrido es cuánto debe moverse el mouse desde el fondo hasta lo alto del margen: más recorrido, más precisión.
    Ejemplo: no sabes cuál es el punto bueno. Pon el margen de 0 a 100, mantén y mueve despacio hasta que el minijuego reaccione. Luego estrecha el margen alrededor, para que todo el movimiento del mouse cubra solo la parte que importa.
trigger-help-pulse-text = Mantener la tecla hace que el gatillo golpee entre el fondo y lo alto del margen al ritmo indicado.
    Ejemplo: el juego pide presionar un gatillo muy rápido. Pon el margen de 0 a 100 y el ritmo en 8 / s, y mantén. Si el juego pierde pulsaciones, baja el ritmo; si las quiere más rápidas, súbelo.
trigger-help-latch-text = Con Fijar marcado, un clic activa el gatillo y el siguiente lo suelta: sin mantener nada.
    Ejemplo: un minijuego pide un gatillo presionado mucho rato mientras miras alrededor. Punto más Fijar: un clic y ahí se queda.
trigger-help-steps-text = 1. Pon la pausa y abre el simulador con Shift+F2.
    2. Lee lo que pide el juego: ¿un gatillo o los dos? ¿Mantenerlo en una zona, llenar o presionar muy rápido?
    3. Elige el modo. Una zona: Punto. Llenar: Rampa. Presionar rápido: Ráfaga. No lo sabes: Medido.
    4. Al principio deja el margen de 0 a 100. Quita la pausa y prueba.
    5. Vuelve a la pausa y ajusta: mueve la marca, estrecha el margen alrededor de lo que funcionó, cambia la velocidad o el ritmo.
    6. Cuando funcione, cierra el simulador con Shift+F2 para recuperar el mouse.
trigger-help-recipes-text = • Quedarse en una zona: Punto en el centro de la zona, el margen alrededor.
    • Llenar despacio: Rampa de 30 a 60 % / s.
    • Presionar rápido: Ráfaga de 6 a 10 / s, margen de 0 a 100.
    • Encontrar el punto: Medido, margen de 0 a 100, y luego estréchalo.
    • Mantener mucho rato: Punto más Fijar.
    • Pulsación completa para arrancar algo: arrastra el tirador de arriba a 100.
trigger-help-away-text = El botón – reduce el simulador a su barra de título, que sigue mostrando cuánto está presionado cada gatillo. Haz clic otra vez para recuperar el resto. Arrastra la barra de título para moverlo.
    Para ocultarlo del todo y que los gatillos sigan funcionando, desmarca «Apagar con la ventana oculta» y presiona Shift+F2.
trigger-help-limits-text = Solo maneja los gatillos. Los minijuegos en los que hay que girar un stick (tornillos, diales), darle un toque (golf, billar) o presionar un botón a ritmo (cardio) necesitan una versión futura.

## Windows' own message boxes

box-launcher-title = JF PC Native Controls: el juego no se inició
box-launcher = El teclado y el mouse propios del lanzador están activados, y no pueden funcionar junto con el mod JF PC Native Controls.

    Desactívalos primero: el README.md de JF PC Native Controls explica cómo, en «Install», junto al nombre de tu lanzador. Cierra el lanzador antes de cambiar sus ajustes.

    Para jugar sin JF PC Native Controls, saca native_input.dll de la carpeta mods.
box-truekeys-installed = TrueKeys está funcionando a la vez que el mod JF PC Native Controls. Los dos cambian las mismas teclas, así que algunas no funcionarán, por ejemplo los botones izquierdo y derecho del mouse.

    Cierra el juego y quédate solo con uno de los dos.

    Para jugar con JF PC Native Controls:
    - Si tu lanzador tiene un ajuste de TrueKeys, desactívalo ahí.
    - Si no, abre el instalador de TrueKeys, elige la carpeta del juego y presiona Uninstall. No borres sus archivos a mano: sustituye a uno de los del juego.

    Para jugar con TrueKeys, saca native_input.dll de la carpeta mods.
box-truekeys-built-in = El TrueKeys integrado en tu lanzador está funcionando a la vez que el mod JF PC Native Controls. Los dos cambian las mismas teclas, así que algunas no funcionarán, por ejemplo los botones izquierdo y derecho del mouse.

    Cierra el juego y quédate solo con uno de los dos.

    Para jugar con JF PC Native Controls, desactiva el teclado y el mouse propios del lanzador. El README.md de JF PC Native Controls explica cómo, en «Install», junto al nombre de tu lanzador.

    Para jugar con TrueKeys, saca native_input.dll de la carpeta mods.
