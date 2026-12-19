import { serve } from "./mini-mcp.mjs";

let loggedIn = false;
const cart = new Map();
const NO = "No active yerevan-city.am session, call request_login_code then confirm_login_code first";
const none = { type: "object", properties: {} };
const names = ["request_login_code", "confirm_login_code", "search_products", "list_addresses", "add_to_cart", "remove_from_cart", "get_cart"];
const ok = (o) => ({ content: [{ type: "text", text: typeof o === "string" ? o : JSON.stringify(o) }] });
const err = (t) => ({ isError: true, content: [{ type: "text", text: t }] });
const view = () => ({ totalPrice: [...cart.values()].reduce((s, x) => s + x.price * (x.count || 1), 0), deliveryFee: 500, items: [...cart.values()], address: { id: 1, street: "Test st 1", city: "Yerevan" } });

serve("fake-city", names.map((name) => ({ name, description: name, inputSchema: none })), async (params) => {
  const a = params.arguments ?? {};
  if (params.name === "request_login_code") return ok(`SMS code sent to ${a.phone}`);
  if (params.name === "confirm_login_code") {
    if (a.code !== "1234") return err("wrong code");
    loggedIn = true;
    return ok("Logged in");
  }
  if (!loggedIn) return err(NO);
  if (params.name === "list_addresses") return ok([{ id: 1, isDefault: true }]);
  if (params.name === "add_to_cart") {
    const id = a.productId;
    if (id === 999) { cart.set(id, { id, name: "Ghost", price: 100, count: 1, isMissing: true, availableCount: 0 }); return ok({ addedItem: cart.get(id), totalPrice: 0, deliveryFee: 0 }); }
    cart.set(id, { id, name: `Product ${id}`, price: 1000, count: a.count ?? 1, weight: a.grams ?? 0, isMissing: false });
    return ok({ addedItem: cart.get(id), ...view() });
  }
  if (params.name === "remove_from_cart") { cart.delete(a.productId); return ok("Removed from cart"); }
  if (params.name === "get_cart") return ok(view());
  return err("unknown");
});
