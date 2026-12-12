# Cobro con tarjeta: Mercado Pago Point

Guía para conectar la terminal Point al programa y probarla (D50). Se hace **una vez en cada computadora**: cada una tiene su propia cuenta de Mercado Pago, su terminal y su base de datos, y el dinero de cada cobro cae en la cuenta de esa terminal.

> La credencial (Access Token) es como la llave de la cuenta. Solo se escribe en Configuración del programa, en la computadora donde se va a usar. Nunca se manda por chat, correo ni se sube al repositorio.

## Cómo funciona al vender

1. En Vender, **Tarjeta** y luego **Cobrar $X en la terminal**.
2. El monto aparece solo en la terminal. El cliente pasa, inserta o acerca su tarjeta (o su celular).
3. El programa pregunta cada 2 segundos. Cuando Mercado Pago dice "aprobado", la venta se cierra sola, igual que en efectivo.
4. Si se rechaza o vence, la venta sigue abierta para intentar otra vez o cobrar en efectivo.
5. **Cancelar cobro** quita el cobro de la terminal si el cliente se arrepiente.
6. Mientras la terminal espera, el ticket no se puede cambiar. Si el programa se cierra a medias, al abrirlo retoma el cobro.

**Sin internet:** cobra directo en la terminal y en el programa usa **Tarjeta (manual)**, que solo marca la venta como pagada con tarjeta.

En **Caja** y en el corte, lo cobrado con tarjeta sale aparte: no entra en el efectivo que debe haber en la caja, porque llega a la cuenta de Mercado Pago.

## Probar sin terminal (credenciales de prueba)

Sirve para ver todo el flujo antes de tener la terminal.

1. Entra a [Mercado Pago Developers](https://www.mercadopago.com.mx/developers) con tu cuenta y abre **Tus integraciones**.
2. **Crear aplicación**. Cuando pregunte qué vas a integrar, elige pagos presenciales con **Point** (API de Orders).
3. En la aplicación, abre **Credenciales de prueba** y copia el **Access Token**.
4. En el programa: **Configuración**, **Mercado Pago**, pega el Access Token y toca **Guardar credencial**. El programa lo revisa con Mercado Pago y dice a qué cuenta pertenece.
5. Toca **Probar sin terminal**. Se usa la terminal virtual de Mercado Pago.
6. En Vender agrega productos, toca **Tarjeta** y **Cobrar en la terminal**. Como es la terminal de prueba, aparecen botones para simular lo que hace el cliente: **Pagó**, **Tarjeta rechazada** y **No pagó (venció)**. Mercado Pago tarda hasta 10 segundos en cambiar el estado.
7. Revisa que la venta salga en "Ventas de hoy" como pagada con tarjeta y en Caja como "Con tarjeta".

Para terminar la prueba: **Desconectar terminal** y **Quitar credencial**.

## Conectar la terminal de verdad

Hace falta, en esa computadora:

- La terminal Point encendida, con internet y **ligada a la cuenta** de Mercado Pago de ese negocio (se liga desde la app de Mercado Pago al activarla).
- La aplicación creada en Mercado Pago Developers **con esa misma cuenta**, y su **Access Token de producción** (en **Credenciales de producción**).

Pasos:

1. **Configuración**, **Mercado Pago**: pega el Access Token de producción y **Guardar credencial**.
2. **Buscar terminales de la cuenta** y en la terminal correcta **Usar esta**. El programa la pasa a "modo integrado" (PDV): desde entonces cobra lo que se mande desde Vender. Puede que haya que reiniciar la terminal para que tome el cambio.
3. Haz un cobro pequeño de prueba con una tarjeta real y revisa que llegue a la cuenta.

**Desconectar terminal** la regresa a "cobra sola" (necesita internet).

## Dos lugares (tienda y casa)

Se repiten los pasos en cada computadora con su propia cuenta y terminal. No se comparte nada entre ellas: ni la credencial ni la terminal ni las ventas.

## Pendiente de confirmar con la terminal real

- Si en modo integrado la terminal deja cobrar a mano cuando la computadora no tiene internet. Si no deja, para "Tarjeta (manual)" hay que regresarla a "cobra sola".
- Qué ticket imprime la terminal en modo integrado.
- Devoluciones desde el programa y meses sin intereses: quedaron para después (D50).

Documentación de Mercado Pago: [Point, procesamiento de pagos](https://www.mercadopago.com.mx/developers/es/docs/mp-point/payment-processing) y [probar la integración](https://www.mercadopago.com.mx/developers/es/docs/mp-point/integration-test).
