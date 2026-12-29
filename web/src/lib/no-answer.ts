// A request that got no answer: "You're offline" only when this computer is.
import { t } from "@/lib/i18n";
export const noAnswer = () => (typeof navigator !== "undefined" && navigator.onLine === false ? t("You're offline") : t("The app didn't answer. Try again."));
