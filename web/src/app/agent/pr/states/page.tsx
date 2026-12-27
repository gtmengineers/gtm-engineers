"use client";
import { MediaStates } from "../../linkedin/_shared/states";
import { prSpec } from "../_ui/spec";

/** Review list of every PR & Media screen and state (not product). */
export default function PrStates() { return <MediaStates spec={prSpec} />; }
