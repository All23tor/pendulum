# Plan de experimentación y validación del simulador de péndulos

## 1. Objetivo y prioridades

Completar el simulador de Rust para comparar integradores, medir precisión y rendimiento, y estudiar sensibilidad a condiciones iniciales. Entregar el código y los resultados reales de ejecución en el repositorio, listos para su consulta y reutilización.

| Dato | Valor |
| --- | --- |
| Repositorio | https://github.com/All23tor/pendulum |
| Referencia revisada | `main`, commit `a43be7f3de9c4768105aaacbd43aa21b39447cf0` |
| Fecha de planificación | 16 de diciembre de 2026 |
| Entrega indicada por el equipo | 21:00, zona `America/Lima` |
| Prioridad | Obtener y publicar una implementación utilizable y evidencias reproducibles dentro del plazo |

Este documento es una guía de implementación. La redacción del informe y las diapositivas queda fuera de las tareas del encargado del código.

### Forma de trabajar

- Revisar el estado actual de la rama y reutilizar los avances que ya existan.
- Implementar los bloques en el orden indicado. Resolver las decisiones técnicas rutinarias directamente.
- Aplicar cambios pequeños que permitan compartir el motor entre la aplicación gráfica y los experimentos.
- Mantener las comprobaciones breves. No introducir objetivos de cobertura, integración continua, una batería nueva de tests ni una refactorización general.
- Guardar avances y resultados por etapas. Un problema en un escenario no debe impedir ejecutar los demás ni publicar lo obtenido.
- Mantener Lyapunov dentro del alcance. Si sus estimaciones no se estabilizan, conservarlas con estado `inconcluso` y documentar qué se alcanzó a comprobar.

Los valores numéricos de este documento son decisiones iniciales propuestas para cerrar el trabajo. Si un ajuste resulta necesario, conservarlo en la configuración y explicar el motivo en el registro de ejecución.

## 2. Alcance del código

| Componente | Implementación requerida |
| --- | --- |
| Física | Estados, parámetros, integradores y energía en `f64` |
| Péndulo simple | Euler explícito, Euler-Cromer, Störmer–Verlet y RK4 |
| Péndulo doble | Euler explícito, Euler-Cromer y RK4 |
| Experimentos | Seis escenarios, cuatro pasos temporales por escenario y ejecución sin ventana |
| Precisión | Referencias independientes, errores angulares y convergencia |
| Conservación | Energía y desviación energética absoluta y normalizada |
| Rendimiento | Tiempos del cálculo numérico, calentamiento y repeticiones |
| Sensibilidad | Estimación de Lyapunov por escenario del doble y horizonte numérico de predictibilidad |
| Salidas | CSV, figuras, tablas, configuración, entorno y resumen de ejecución publicados en Git |

La aplicación gráfica existente debe seguir siendo utilizable. Las conversiones a `f32` se limitarán a la representación visual cuando Raylib las necesite.

Quedan fuera del alcance los integradores implícitos, Verlet para el doble, la implementación de un motor hamiltoniano canónico nuevo, la estimación de Lyapunov para cada combinación de integrador y paso, y el rediseño de la interfaz.

En el doble, conservar la denominación `Euler-Cromer`. No atribuir a esa actualización en ángulos y velocidades las propiedades del Euler simpléctico canónico para un Hamiltoniano no separable.

## 3. Punto de partida y organización mínima

La revisión de referencia identificó tres integradores en `src/pendulum.rs` y `src/double_pendulum.rs`, energía del doble, una comparación visual RK4/Euler-Cromer y 18 tests definidos. La física usa `f32`. El simple avanza con el tiempo de cada fotograma y la comparación del doble utiliza un paso fijo de 0.005 s. No se ha confirmado aquí la ejecución de esos tests.

| Archivo o área | Cambio previsto |
| --- | --- |
| `src/pendulum.rs` | Migrar física a `f64`, añadir energía y Verlet |
| `src/double_pendulum.rs` | Migrar a `f64` y reutilizar los tres métodos y la energía existentes |
| `src/main.rs`, `src/system.rs`, `src/comparison.rs` | Adaptar tipos y llamadas que cambien, manteniendo el funcionamiento visual |
| `src/lib.rs` y organización de módulos | Exponer la física compartida para el ejecutor experimental |
| `src/bin/experiments.rs` | Añadir ejecución sin ventana y medición de rendimiento |
| `configs/experiments.json` | Centralizar parámetros, escenarios y opciones del análisis |
| `scripts/` | Automatización, referencias, métricas, figuras y Lyapunov |
| `results/entrega/` | Publicar las evidencias de la ejecución final |

Estos nombres son una estructura recomendada. Adaptarlos si ya hay una organización equivalente, manteniendo comandos y rutas documentados.

Usar Rust y Cargo compatibles con las dependencias actuales, y Python 3 con `numpy`, `scipy` y `matplotlib`. `pandas` es opcional. Actualizar `Cargo.lock` si se añade alguna dependencia necesaria.

Para facilitar la ejecución sin un escritorio, se recomienda aislar Raylib mediante una feature `gui`, activa por defecto, y habilitar el binario experimental con `--no-default-features`. El motor físico compartido no debe depender del renderizado. Conservar el comportamiento de `cargo run --release --locked` para la aplicación, configurando `default-run` si se añade otro binario.

No convertir la instalación o el rediseño gráfico en una tarea adicional del proyecto. Adaptar la preparación al sistema operativo disponible y registrar el entorno utilizado.

## 4. Configuración experimental

### Parámetros comunes

| Parámetro | Valor inicial |
| --- | --- |
| Gravedad | 9.81 m/s² |
| Masa del simple | 1 kg |
| Longitud del simple | 1 m |
| Masas del doble | 1 kg y 1 kg |
| Longitudes del doble | 1 m y 1 m |
| Amortiguamiento y forzamiento | 0 |
| Velocidades angulares iniciales | 0 rad/s |
| Duración de cada trayectoria base | 60 s |
| Muestreo exportado | Cada 0.02 s, incluyendo el estado inicial |
| Ventana inicial de error y convergencia | De 0 a 2 s |
| Horizonte de cada integración del benchmark | 2 s |

### Escenarios y tamaños de paso

| Escenario | Modelo | Ángulo inicial o par de ángulos, en radianes |
| --- | --- | --- |
| S1 | Simple | 0.10 |
| S2 | Simple | 1.00 |
| S3 | Simple | 2.40 |
| D1 | Doble | 0.10, 0.12 |
| D2 | Doble | 1.40, 1.00 |
| D3 | Doble | 2.50, −2.00 |

- Para el simple, usar `h = 0.02, 0.01, 0.005, 0.0025` s.
- Para el doble, usar `h = 0.01, 0.005, 0.0025, 0.00125` s.

Se ejecutarán **48 casos del simple y 36 del doble, 84 casos base en total**. Las referencias, las repeticiones de rendimiento y las ejecuciones de Lyapunov son adicionales.

Construir el tiempo mediante índices enteros y `t = n*h`. La frecuencia de exportación propuesta es un múltiplo entero de todos los pasos. Conservar el paso físico de cada método aunque se exporten menos muestras.

Los experimentos usarán su configuración explícita. Si las capturas de la aplicación conservan otros valores visuales o condiciones iniciales, registrar esos parámetros y distinguir esas capturas de las ejecuciones tabuladas.

## 5. Bloque A — Motor numérico

### A1. Tipos y parámetros

Migrar a `f64` las variables físicas, constantes, evaluaciones trigonométricas, estados intermedios y valores de energía. Revisar también constantes y construcciones de estados en los tests existentes para que compilen con los nuevos tipos.

Reutilizar las ecuaciones del repositorio. El binario experimental y la interfaz deben llamar a las mismas implementaciones de los integradores.

### A2. Energía del péndulo simple

Añadir el cálculo siguiente, conservando unidades del SI.

$$
E = \tfrac12 mL^2\omega^2 + mgL(1-\cos\theta).
$$

Conservar la energía del doble y registrar su convención de cero de potencial. La desviación se calcula respecto de la energía inicial de cada ejecución.

### A3. Störmer–Verlet para el simple

Implementar la forma velocity-Verlet para los experimentos sin amortiguamiento.

$$
a(\theta)=-\frac{g}{L}\sin\theta,
$$

$$
\omega_{n+1/2}=\omega_n+\frac{h}{2}a(\theta_n),
\qquad
\theta_{n+1}=\theta_n+h\omega_{n+1/2},
$$

$$
\omega_{n+1}=\omega_{n+1/2}+\frac{h}{2}a(\theta_{n+1}).
$$

Permitir seleccionar `euler`, `euler_cromer`, `verlet` y `rk4` en el simple. Una solicitud de `verlet` para el doble debe devolver un mensaje claro de método no disponible.

**Salida del bloque** — motor compilable, cuatro métodos para el simple y tres para el doble, sin ampliar el diseño visual.

## 6. Bloque B — Ejecutor y datos

Crear un binario que ejecute un escenario a partir de sus parámetros, método, paso y duración. No utilizar el reloj de los fotogramas. El controlador Python puede leer el JSON común y llamar al binario para cada combinación.

Guardar una fila por ejecución en `runs.csv`, con identificador, modelo, método, escenario, paso, duración solicitada, tiempo alcanzado y estado. Guardar las trayectorias muestreadas en archivos separados.

Columnas mínimas de cada trayectoria, con nombres estables en inglés para los scripts.

```text
time_s,theta1_rad,omega1_rad_s,theta2_rad,omega2_rad_s,energy_j
```

En el simple, dejar vacías las columnas del segundo brazo o utilizar un esquema específico documentado. No confundir una columna ausente con un valor físico igual a cero.

Acumular el máximo error energético en todos los pasos físicos y señalarlo en las métricas. Las curvas exportadas pueden usar la frecuencia de 0.02 s.

### Ejecuciones que divergen

Si aparece `NaN`, infinito u otro fallo de integración, conservar el tramo válido, registrar el instante y la causa, y continuar el lote. No sustituir estados por ceros, recortar velocidades para aparentar estabilidad ni descartar silenciosamente una combinación.

Mantener una fila de resultados para cada uno de los 84 casos previstos, incluidos los incompletos. Las métricas deberán indicar la duración realmente utilizada.

**Salida del bloque** — 84 casos registrados y sus datos accesibles, con estados de fallo explícitos cuando corresponda.

## 7. Bloque C — Referencias, errores y rendimiento

### C1. Referencia del simple

Los tres escenarios tienen velocidad inicial nula y amplitud inferior a π. Usar una referencia independiente basada en `scipy.special.ellipj` y `ellipk`.

Con `k = sin(theta0/2)`, `m_ell = k*k`, `Omega = sqrt(g/L)` y `u = ellipk(m_ell) - Omega*t`, calcular

$$
\theta_{\rm ref}(t)=2\arcsin\left[k\,\operatorname{sn}(u\mid m_{\rm ell})\right],
\qquad
\omega_{\rm ref}(t)=-2k\Omega\,\operatorname{cn}(u\mid m_{\rm ell}).
$$

SciPy recibe el parámetro `m_ell`, que es el cuadrado del módulo `k`. El período de referencia es `4*ellipk(m_ell)/Omega`.

### C2. Referencia del doble

Implementar las ecuaciones físicas de manera independiente en Python y usar `solve_ivp` con `method="DOP853"`. Evaluar en los mismos tiempos físicos de los CSV.

Valores iniciales propuestos para la referencia principal y su comprobación.

| Integración | `rtol` | `atol` |
| --- | --- | --- |
| Principal | `1e-10` | `1e-12` |
| Refinada | `1e-12` | `1e-14` |

Guardar la diferencia entre ambas referencias. Para el horizonte de predictibilidad, considerar inicialmente verificado el prefijo temporal donde su distancia normalizada permanece por debajo de `1e-3`. Registrar el final de ese intervalo como `reference_valid_until_s`. Este umbral es un criterio operativo configurable, no una garantía de exactitud global.

Para medir errores y convergencia, comparar además la discrepancia entre referencias con el error observado de cada método, usando la misma magnitud y ventana. Si son comparables, marcar la métrica como `limitada_por_referencia` y evitar inferir un orden fiable. El umbral del horizonte no certifica precisión suficiente para resolver errores pequeños de RK4.

### C3. Métricas y ventanas

- Calcular RMSE y error máximo angular en la ventana común de 0 a 2 s. Si esa ventana no es válida para una ejecución o su referencia, marcar la métrica como no disponible.
- Para diferencias angulares usar `atan2(sin(delta), cos(delta))`. No envolver artificialmente el estado durante la integración.
- Calcular el orden observado con `p = log2(error(h)/error(h/2))` y guardar los valores obtenidos. Las pendientes orientativas son 1 para Euler y Euler-Cromer, 2 para Verlet y 4 para RK4 cuando domina el error de discretización. No forzar esas pendientes si los datos no están en ese régimen.
- Mostrar energía y desviación energética durante los 60 s o hasta el fallo de cada ejecución.
- Guardar error energético absoluto en J y normalizado mediante `abs(E-E0)/max(abs(E0),E_scale)`.
- Usar `E_scale = m*g*L` en el simple y `E_scale = (m1+m2)*g*L1 + m2*g*L2` en el doble. Conservar `E0` y la escala en los metadatos.

La ventana corta sirve para comparar precisión antes de que la separación de trayectorias domine el error del doble. Las curvas largas permiten observar la evolución energética y las limitaciones de cada método.

### C4. Rendimiento

Usar `std::time::Instant` en Rust, compilación `release` y el mismo equipo para todas las combinaciones.

1. Medir integraciones de 2 s físicos con los parámetros y el paso de cada caso.
2. Calibrar un bloque de varias integraciones si es necesario para que cada muestra dure al menos unos 20 ms. Cada integración comienza en el mismo estado inicial.
3. Ejecutar un calentamiento y guardar nueve muestras por combinación.
4. Medir el cálculo del integrador, excluyendo compilación, renderizado, energía, exportación y generación de figuras.
5. Hacer observables los estados iniciales y finales mediante `std::hint::black_box` para evitar que el compilador elimine el trabajo.
6. Guardar las muestras, número efectivo de pasos, repeticiones, mediana e intervalo intercuartílico. Normalizar por los pasos realmente ejecutados.

Registrar el alcance exacto del cronómetro y cualquier pequeño costo de reinicio incluido. Identificar los tiempos como correspondientes a integraciones de 2 s. No presentarlos como tiempos medidos de las trayectorias de 60 s.

No utilizar los FPS de Raylib como indicador del costo de los integradores. Tampoco mezclar los tiempos de Python con los tiempos del motor Rust.

**Salida del bloque** — referencias guardadas, métricas por ejecución, tablas de convergencia y muestras reales de rendimiento.

## 8. Bloque D — Predictibilidad y Lyapunov

### D1. Distancia de estado y horizonte numérico

Para el doble usar el orden de estado `[theta1, omega1, theta2, omega2]`. Definir `Omega_scale = sqrt(g/L1)` y normalizar las diferencias de velocidad dividiéndolas por esa escala. Las diferencias angulares se calculan módulo 2π. La distancia será la norma euclídea del vector resultante.

Comparar cada trayectoria Rust con la referencia principal dentro del intervalo donde esa referencia esté verificada. Usar inicialmente un umbral de distancia de `0.1` y una superación sostenida durante `0.1` s. Guardar el primer cruce que pueda confirmarse con esa duración.

Registrar el estado del resultado como `observado`, `no_observado_en_intervalo`, `referencia_no_confiable` o `ejecucion_fallida`, según corresponda. Conservar el límite temporal observado y evitar convertir un resultado no observado en un horizonte igual a 60 s. Un cruce cercano al final sin duración suficiente queda sin confirmar.

### D2. Estimación de Lyapunov por escenario

Implementar en Python un cálculo adicional para D1, D2 y D3. Su finalidad es caracterizar esos escenarios mediante una integración independiente. No se pide repetirlo para las 36 combinaciones del doble en Rust.

Integrar un estado base y otro cercano con DOP853, usando la misma normalización de estado. En cada intervalo, medir la separación, acumular su crecimiento logarítmico y renormalizar la perturbación conservando la dirección. La renormalización requiere continuar las integraciones desde el estado perturbado actualizado.

| Parámetro | Valor inicial propuesto |
| --- | --- |
| Separación inicial normalizada `delta0` | `1e-7` |
| Dirección inicial | Perturbación del primer ángulo |
| Intervalo de renormalización `tau` | 0.5 s |
| Transitorio | 20 s |
| Tiempo de acumulación posterior | 200 s |
| Tolerancias de integración | `rtol=1e-11`, `atol=1e-13` |

Durante el transitorio, renormalizar sin acumular en la estimación final. Después, guardar la curva acumulada

$$
\widehat\lambda(t)=\frac{1}{t}\sum_j\ln\frac{d_j}{\delta_0},
$$

donde `t` es el tiempo acumulado después del transitorio y `d_j` es la separación antes de cada renormalización. La unidad es s⁻¹.

Guardar para cada escenario los resultados a 100 y 200 s de acumulación. En D3 realizar una comprobación limitada cambiando por separado `delta0` a `1e-8`, `tau` a 0.25 s y las tolerancias a `1e-12`/`1e-14`. Conservar las variaciones observadas en la tabla de resultados.

Si el valor cambia de signo, se mantiene cerca de cero o no muestra estabilización, marcar `inconcluso` y explicar la evidencia. No clasificar un escenario como caótico por su energía o por el simple desacuerdo entre dos integradores. Si queda tiempo, se puede extender una vez la acumulación del caso dudoso hasta 400 s, registrando el cambio.

**Salida del bloque** — curvas y tablas de horizonte y Lyapunov, parámetros del cálculo y estados de interpretación explícitos, incluidos resultados inconclusos.

## 9. Bloque E — Automatización y evidencias en Git

### Interfaz de ejecución esperada

Implementar un comando que coordine el proceso completo y permita repetir etapas sin volver a generar todo. Los siguientes nombres son una interfaz propuesta que aún debe implementarse.

```bash
python scripts/run_experiments.py --config configs/experiments.json --output results/entrega --all
```

El controlador debe compilar una sola vez, ejecutar el lote y los benchmarks, y llamar al análisis y a Lyapunov. Debe imprimir el avance y conservar los archivos obtenidos si una etapa falla.

Dejar disponibles también comandos separados equivalentes a los siguientes.

```bash
cargo build --release --locked --no-default-features --bin experiments
python scripts/run_experiments.py --config configs/experiments.json --output results/entrega
python scripts/analyze.py --input results/entrega
python scripts/lyapunov.py --config configs/experiments.json --output results/entrega
```

Los ejemplos usan `python`. Adaptar a `python3` o al ejecutable del entorno virtual según el sistema, y documentar los comandos realmente comprobados.

### Contenido obligatorio de `results/entrega/`

| Ruta propuesta | Contenido |
| --- | --- |
| `README.md` | Índice de resultados, comandos utilizados, cantidades de casos completados y fallidos, hallazgos medidos y limitaciones |
| `config.json` | Copia exacta de la configuración ejecutada |
| `manifest.json` | Commit del código, fecha y zona horaria, sistema operativo, CPU, memoria, versiones y opciones de compilación |
| `runs.csv` | Los 84 casos base y su estado |
| `trajectories/` | CSV de trayectorias y energía, muestreados cada 0.02 s |
| `references/` | Referencias del simple y doble y comparación entre las tolerancias del doble |
| `metrics.csv` | Errores, desviaciones energéticas, duración válida y estados de las métricas |
| `benchmarks.csv` | Muestras de rendimiento y sus cantidades de pasos y repeticiones |
| `lyapunov/` | Curvas acumuladas y tabla de parámetros, refinamientos y estimaciones |
| `horizons.csv` | Cruces confirmados, intervalos observados y estados del horizonte |
| `tables/` | Tablas legibles de errores, convergencia, energía y rendimiento, con CSV de respaldo |
| `figures/` | Gráficas PNG y, cuando sea directo, versiones PDF vectoriales |
| `logs/` | Resumen de compilación y ejecución, fallos y comandos relevantes |

Las figuras deben cubrir trayectorias, error angular, desviación energética, convergencia, costo por paso, costo frente a precisión, horizonte y Lyapunov. Se pueden agrupar escenarios en paneles para producir un conjunto compacto. Incluir unidades, método, escenario, paso y ventana temporal en títulos, leyendas o pies asociados.

La curva de costo frente a precisión utilizará el costo y el error de la misma combinación y la ventana de 2 s. Una métrica no válida se identifica como tal y no se usa para ordenar métodos.

Para los datos numéricos, conservar la precisión de exportación suficiente para el análisis en `f64`. No redondear los CSV a los pocos decimales de una etiqueta gráfica.

Se pueden incluir capturas reales de la interfaz si hay escritorio disponible. La captura no debe bloquear el resto del lote. Identificar sus parámetros y evitar imágenes de simulaciones presentadas como si fueran ejecuciones medidas.

### Publicación

1. Seguir la rama de trabajo acordada por el equipo, conservando los cambios ajenos.
2. Hacer commit de la implementación que se ejecutará y guardar su SHA como `code_commit`.
3. Ejecutar el proceso y revisar brevemente las salidas.
4. Añadir al repositorio el código, configuración, scripts y contenido de `results/entrega/`. Comprobar que `.gitignore` no oculte las evidencias.
5. Hacer commit y push de los resultados a la rama de entrega.
6. Comunicar la URL de la rama o commit y la ruta del índice de resultados para que puedan consultarse desde GitHub.

Mantener fuera de Git `target/`, `.venv/`, cachés y binarios compilados. El muestreo de trayectorias reduce el volumen. Si es necesario comprimir CSV grandes, mantener los resúmenes en texto y documentar la descompresión. No dejar las únicas copias de datos o figuras en una carpeta local sin publicar.

Si la publicación falla por falta de permisos o conectividad, conservar los commits y resultados y comunicar el bloqueo concreto. No declarar que están disponibles en GitHub hasta comprobar que el push terminó correctamente.

## 10. Verificación breve y cierre

La verificación debe concentrarse en errores que invaliden la entrega.

- Compilar el ejecutor experimental y comprobar que los cambios de tipos compilen también en la aplicación cuando estén disponibles sus dependencias gráficas.
- Ejecutar la suite rápida existente si el entorno lo permite. Corregir errores introducidos por los cambios, sin ampliar la batería de tests.
- Hacer una ejecución breve representativa del simple con Verlet y del doble con RK4 antes del lote completo. Comprobar condiciones iniciales, tiempos y datos finitos.
- Aprovechar las métricas del propio lote para revisar que las referencias y errores sean coherentes. Si aparece una anomalía concreta, investigarla sin perseguir cobertura adicional.
- Abrir un CSV y unas pocas figuras para comprobar columnas, unidades y legibilidad. Registrar las comprobaciones realmente realizadas.

### Lista final de entrega

- [ ] Física en `f64`, energía del simple y Verlet del simple implementados.
- [ ] Cuatro métodos para el simple y tres para el doble accesibles desde el ejecutor.
- [ ] Los 84 casos base constan en el registro, con sus resultados o fallos explícitos.
- [ ] Referencias, errores, convergencia, energía y rendimiento calculados y guardados.
- [ ] Horizonte y Lyapunov ejecutados con sus estados y limitaciones registrados.
- [ ] CSV, tablas, figuras, configuración y entorno publicados junto al código.
- [ ] README con comandos comprobados y ubicación de los resultados.
- [ ] URL de la rama o commit de entrega comunicada al equipo.

El cierre debe distinguir lo implementado, lo ejecutado y lo que quedó pendiente. Una estimación inconclusa es un resultado registrado. Una función sin implementar o un cálculo no ejecutado debe identificarse como pendiente.

## Referencias técnicas de apoyo

- [Código revisado del proyecto](https://github.com/All23tor/pendulum/tree/a43be7f3de9c4768105aaacbd43aa21b39447cf0).
- [SciPy — `solve_ivp` y DOP853](https://docs.scipy.org/doc/scipy/reference/generated/scipy.integrate.solve_ivp.html).
- [SciPy — funciones elípticas `ellipj`](https://docs.scipy.org/doc/scipy/reference/generated/scipy.special.ellipj.html).
- [SciPy — integral elíptica `ellipk`](https://docs.scipy.org/doc/scipy/reference/generated/scipy.special.ellipk.html).
- [Rust — `std::hint::black_box` para mediciones](https://doc.rust-lang.org/std/hint/fn.black_box.html).
- [Skokos — cálculo de exponentes característicos de Lyapunov](https://arxiv.org/abs/0811.0882).
