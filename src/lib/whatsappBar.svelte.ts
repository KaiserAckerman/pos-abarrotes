// Renglón de arriba de la pestaña WhatsApp (aviso y "Volver a cargar
// WhatsApp"). Se oculta o se muestra con el botón que sale en la barra de
// pestañas solo mientras se ve WhatsApp (D53). Se recuerda en esta
// computadora.

const KEY = "pos.whatsappHintHidden";

export const whatsappBar = $state({ hidden: localStorage.getItem(KEY) === "1" });

export function toggleWhatsappBar() {
  whatsappBar.hidden = !whatsappBar.hidden;
  localStorage.setItem(KEY, whatsappBar.hidden ? "1" : "0");
}
