import { Painter, type Order } from "./pintor";
const painter = new Painter();
self.onmessage = (e: MessageEvent<Order>) => painter.take(e.data);
