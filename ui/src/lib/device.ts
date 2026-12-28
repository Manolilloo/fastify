// ¿Es la versión de móvil? Se decide al compilar («vite build --mode movil»), no mirando la pantalla.
export const phone = import.meta.env.MODE === "movil";
