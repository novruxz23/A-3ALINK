// Things DeX learns while it runs and that the views only read.

import type { OfficeApp } from "./native";

export const DexLive: { office: OfficeApp[]; officeAt: number } = { office: [], officeAt: 0 };
