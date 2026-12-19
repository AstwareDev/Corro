"use client";
import { createContext, useContext } from "react";

const Ctx = createContext<string[]>([]);
export const PluginsProvider = Ctx.Provider;
export const useConnectedPlugins = () => useContext(Ctx);
