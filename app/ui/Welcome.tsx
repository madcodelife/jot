// The first run's welcome: Jot's icon and line, what an AI app does once it is
// connected to the notes, and "Open Settings" to the settings' AI page, where
// it is connected in a press ("Later" summons the panel instead). It shows
// once (`firstRun`, app/store.ts); the empty list's "Connect an AI App…" leads
// to the same page afterwards.
import { Image, signal, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import { t } from "nsh/i18n";
import { summon } from "../store";
import appIcon from "./app-icon.svg";
import { PushButton } from "./controls";
import { openSettings } from "./Settings";
import { fade } from "./themes";

/** The window's size (fixed) and the strip at its top the traffic lights sit in. */
const WIDTH = 400;
const HEIGHT = 384;
const TITLE_BAR = 32;

/** The welcome shows. */
export const welcomeOpen = signal(false);

/** What an AI app can do with the notes, a line each. */
const POINTS = ["save", "find", "todos"] as const;

export function WelcomeWindow() {
  const close = () => welcomeOpen.set(false);
  return (
    <Window
      id="welcome"
      kind="normal"
      title={t("welcome.title")}
      open={welcomeOpen()}
      onOpenChange={({ open }) => welcomeOpen.set(open)}
      ref={(r) => r?.focus()}
      defaultSize={{ width: WIDTH, height: HEIGHT }}
      defaultPosition="center"
      titleBar={{ style: "hidden", height: TITLE_BAR }}
      resizable={false}
      minimizable={false}
      maximizable={false}
    >
      <View testID="welcome" desktop={{ windowDrag: true }} class={`flex-1 items-center bg-sys-bg ${fade()}`} style={{ paddingTop: TITLE_BAR + 8, paddingHorizontal: 36, paddingBottom: 24 }}>
        <Image
          src={appIcon}
          accessibilityLabel="Jot"
          style={{ width: 84, height: 84, marginBottom: 14, boxShadow: [{ x: 0, y: 6, blur: 16, color: "#00000033" }], borderRadius: 19 }}
        />
        <Text role="header" class="font-bold text-sys-fg" style={{ fontSize: 20, letterSpacing: -0.3 }}>
          {t("welcome.title")}
        </Text>
        <Text class="text-sys-muted" style={{ fontSize: 13, marginTop: 4 }}>
          {t("settings.about.tagline")}
        </Text>
        <View class="self-stretch" style={{ marginTop: 22, gap: 8 }}>
          <Text class="text-sys-fg" style={{ fontSize: 13, lineHeight: 19 }}>
            {t("welcome.connect")}
          </Text>
          <Each of={[...POINTS]} key={(point) => point}>
            {(point) => (
              <View class="flex-row items-center" style={{ gap: 8, paddingLeft: 4 }}>
                <View class="bg-sys-accent" style={{ width: 5, height: 5, borderRadius: 2.5 }} />
                <Text class="text-sys-fg" style={{ fontSize: 13 }}>
                  {t(`welcome.points.${point()}`)}
                </Text>
              </View>
            )}
          </Each>
        </View>
        <View class="flex-1" />
        <View class="flex-row self-stretch justify-end" style={{ gap: 10 }}>
          <PushButton
            testID="welcome-later"
            label={t("welcome.later")}
            onPress={() => {
              close();
              summon();
            }}
          />
          <PushButton
            testID="welcome-settings"
            primary
            label={t("welcome.open_settings")}
            onPress={() => {
              close();
              openSettings("ai");
            }}
          />
        </View>
      </View>
    </Window>
  );
}
