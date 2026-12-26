// Two properties follow the two coordinates of the same path at constant speed.
import { motion } from "./motion-table.mjs";

export const framesAlong = (segments) => motion({ solve: "along" }, segments);
