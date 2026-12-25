# Hacer salas con Tiled

Las salas son mapas de [Tiled](https://www.mapeditor.org/) en formato JSON
(`.tmj`) dentro de `assets/levels/`. Un capítulo es una lista de salas en
`assets/levels/capituloN.txt`, una por línea y en orden; al tocar la salida de
una sala se pasa a la siguiente.

## Convenciones

- **Tiles de 24×24 px** (el arte va a 3 px por unidad de física; el juego
  escala las coordenadas solo; también acepta mapas de 8 o 16 px). Mapa **no infinito**, capas de tiles
  guardadas en **CSV** (Mapa → Propiedades → Formato de capa de tiles).
- Tilesets externos: `cueva.tsj` (terreno) y `objetos.tsj` (objetos).
- Propiedad de mapa `name` (texto): nombre que se ve en el HUD.
- Propiedad de mapa `strikes` (entero, opcional): golpes por recarga que la
  sala da por supuestos. Las salas que vienen después del colmillo llevan
  `strikes = 2`, para que se puedan jugar (y resolver) sueltas.

### Capas de tiles (tileset `cueva`)

Cada tile tiene la propiedad `kind`: `solid`, `spike_up`, `spike_down`,
`spike_left`, `spike_right` o `deco`. Cualquier capa de tiles cuenta para la
colisión salvo las que empiezan por `deco` (sólo se dibujan).

Los pinchos no son sólidos: matan al tocarlos **moviéndose contra ellos** (unos
que apuntan arriba no matan si se sube a través de ellos). Su zona letal es la
mitad de la celda pegada a la base.

### Capa de objetos (tileset `objetos`)

Inserta los objetos como **objetos-tile** desde el tileset `objetos`: heredan
su clase del tile y se ven en el editor. También vale un rectángulo con la
clase escrita a mano.

| Clase | Qué es | Propiedades |
|---|---|---|
| `spawn` | Aparición de Crock (sus pies, centrados en el objeto). Obligatorio. | |
| `rock` | Roca: impulso normal, recarga el golpe. | |
| `fragile` | Roca frágil: se rompe y reaparece. | |
| `bone` | Hueso colgante: impulso fuerte, no recarga. | |
| `moss` | Musgo: impulso flojo, recarga. | |
| `beetle` | Escarabajo: patrulla su plataforma; golpearlo lo aturde. | `dir` (-1/1) |
| `bat` | Murciélago: vaivén horizontal; golpearlo lo derriba. | `range` (tiles, 3), `dir` |
| `fire` | Zona de fuego: quema la porra (sin golpes dentro). Redimensionable. | |
| `exit` | Salida de la sala. Redimensionable. | |
| `wind` | Corriente de aire ascendente. Redimensionable. | |
| `tusk` | Colmillo de mamut: +1 golpe por recarga hasta el final del capítulo. | |
| `feather` | Pluma: manteniendo salto al caer se planea. Dura hasta salir de la sala, morir o tocar fuego; entonces reaparece en su sitio. | |

## Comprobar que una sala se puede pasar

```bash
cargo run --release -p crock-solver -- assets/levels/mi-sala.tmj --out=ruta.rep
cargo run --release -p crock -- --chapter=1 --room=3 --replay=ruta.rep
```

El solver es una búsqueda en haz sobre la simulación: encuentra *una* ruta
(no necesariamente la prevista ni la más bonita) con las constantes de
`tuning.cfg`. Si dice «sin salida» o «no encontrada», la sala probablemente no
se puede pasar; prueba con `--beam=2000 --secs=40` antes de rediseñarla.

`tools/solve_all.sh` busca rutas **con margen humano**: una decisión cada
50 ms (`--step=12`) y cada una tiene que aguantar llegar 50 ms tarde
(`--late=12`). Si una sala sólo sale con precisión de máquina, avisa.
`--jitter=ruta.rep` mide cuánto aguanta una ruta grabada si se mueven sus
tiempos al azar (sin corregir sobre la marcha, así que es muy pesimista).

Para ver qué hace una ruta (golpes, agarres, colmillo…) y comprobar que usa
la mecánica prevista: `crock-solver sala.tmj --trace=ruta.rep` (con
`SOLVER_DEBUG=1`, también la posición cada 0,1 s). Un buen control de una sala
es quitarle la mecánica nueva y ver que el solver ya **no** encuentra ruta.

Las rutas de `assets/replays/` se comprueban en los tests: tras editar una sala
o cambiar constantes, regenéralas con:

```bash
tools/solve_all.sh                          # todas
tools/solve_all.sh c2-01-el-colmillo.tmj    # sólo esa
```

### Jugarla con un guion

Que el solver encuentre una ruta no significa que una persona pueda pasarla:
encuentra huecos de milisegundos y rebotes que nadie haría. Para comprobarlo,
cada sala tiene un guion en `assets/src/guiones/` con las decisiones de un
jugador por el camino previsto (sintaxis en `tools/solver/src/play.rs`):

```bash
cargo run --release -p crock-solver -- assets/levels/mi-sala.tmj \
  --tuning=assets/tuning.cfg --play=mi-guion.txt --out=partida.rep
```

Muestra la partida paso a paso y la repite 1000 veces con hasta 60 ms de
retraso al azar en cada decisión (`--react`, `--runs`). Un test exige al menos
un 80 % de partidas ganadas. Reglas prácticas que han salido de jugar así:

- Entre rocas a la misma altura, **6 tiles** es cómodo; con 7 se pierde altura
  en cada rebote y la cadena acaba fallando.
- Sobre una roca, deja libre la altura del impulso (**4,6 tiles** la roca,
  **7,7** el hueso) contando desde lo más alto que se puede golpear.
- Planeando con la pluma se avanzan **3 tiles por cada uno que se baja**; deja
  al menos 2 filas de sobra en el aterrizaje.
- Una corriente tiene que servir también si el jugador sube hasta arriba antes
  de moverse.

## Bocetos ASCII (la fuente de las salas incluidas)

Las salas del juego se generan desde bocetos en `assets/src/salas/*.txt` con
`tools/build_rooms.sh` (que llama a `tools/ascii2tmj.py`). Ese script
sobrescribe los `.tmj`: si editas una sala en Tiled, o llevas el cambio al
boceto o dejas de regenerarla. Las salas llevan paredes exteriores de 3 tiles
de grosor (para las rocas grandes); el espacio de juego no cambia.

## Prototipar en ASCII

`tools/ascii2tmj.py` convierte una sala en texto (mismos caracteres que los
tests: `#`, `^ v < >`, `P`, `o x b m e w`, `f`, `E`, `u` corriente, `p` pluma, `t`
colmillo) a `.tmj` con autotiling y
una línea `;! strikes=2` para las propiedades de la sala; las celdas `u`
contiguas se juntan en rectángulos `wind`) y decoración (matas, estalactitas y una capa `deco_rocas` con rocas grandes
sobre las caras de las paredes). Útil para bocetar rápido; después el `.tmj`
es la fuente. En Tiled, las rocas son piezas de varios tiles del tileset
`cueva` (2×2, 1×3, 1×2 y 1×1): se pintan en una capa cuyo nombre empiece por
`deco`, así que no afectan a la colisión.

## Arte

- `tools/gen_art.py` genera el terreno, los objetos y el fondo de cueva
  (`cueva.png`, `objetos.png`, `fondo_*.png`) y los `.tsj`. Si editas esos PNG a mano, no vuelvas a
  ejecutarlo (o lleva los cambios al script).
- Crock sale de su hoja de sprites, `assets/src/crock_hoja.png` (rasterizada
  del SVG original con `tools/svg_pixels.py`). `tools/import_crock.py` la
  recorta, alinea y escribe `assets/gfx/crock.png`; las animaciones que se
  usan están al principio del script.
