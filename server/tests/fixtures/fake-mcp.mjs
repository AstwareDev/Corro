import { serve } from "./mini-mcp.mjs";

const none = { type: "object", properties: {} };
const tools = [
  { name: "echo", description: "Echo a word", inputSchema: { type: "object", properties: { word: { type: "string" } }, required: ["word"] } },
  { name: "big", description: "Lots of text", inputSchema: none },
  { name: "boom", description: "Fails", inputSchema: none },
];
serve("fake", tools, async (params) => {
  if (params.name === "echo") return { content: [{ type: "text", text: JSON.stringify({ word: params.arguments?.word, aqi: 42 }) }] };
  if (params.name === "big") return { content: [{ type: "text", text: "x".repeat(20000) }] };
  return { isError: true, content: [{ type: "text", text: "nope" }] };
});
