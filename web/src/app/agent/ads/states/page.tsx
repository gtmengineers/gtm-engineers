"use client";
import { MediaStates } from "../../linkedin/_shared/states";
import { adsSpec } from "../_ui/spec";

/** Review list of every Ads screen and state (not product). */
export default function AdsStates() { return <MediaStates spec={adsSpec} />; }
