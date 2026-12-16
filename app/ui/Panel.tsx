// The floating panel: a popup window that shows over everything, on every
// desktop, below the top of the screen. It is one glass surface that morphs
// between the summoned capsule (the field alone), the list under it, the
// to-do view, and a note open beside the list, each change a spring. A
// note's version history takes the panel's body at a note's width (the open
// note stays under it, hidden, with its undo).
// Holding ⌥ (or the field's microphone) dictates into the field, or into
// the open note when it has the focus. The ⌥ comes from the native side
// (`Summon.onAppKey`), as a focused input reports no key to the views around
// it: the field has the focus nearly always. ⌥↩ files what is typed in the field
// as a quick note (the inbox, or a to-do when it says a time).
import { Animated, computed, createAnimatedValue, effect, keymap, reduceMotion, signal, Text, token, untracked, View, type AnimatedValue, type InputRef } from "nsh";
import { Button, Input } from "nsh/base";
import { t } from "nsh/i18n";
import { displays, Window, type Display, type WindowRef } from "nsh/desktop";
import { Summon } from "jot/native";
import {
  activate,
  back,
  checkSelected,
  createFromQuery,
  dismiss,
  focusRequest,
  folderError,
  move,
  notice,
  query,
  listRows,
  setQuery,
  stage,
  todoItems,
  todoMode,
  trashCountdown,
  trashed,
  flash,
  editingInPlace,
  undoTrash,
  binName,
  fileQuery,
  filedCountdown,
  filedQuery,
  undoFiled,
} from "../store";
import { actionShortcuts, actionsReturn, actionsTarget, closeActions, fileFromFooter, filteredActions, primaryAction, runShortcut, toggleActions, type Action } from "../actions";
import { ActionPanel, actionsHeight } from "./ActionPanel";
import { DuePicker } from "./DuePicker";
import { emojiInPanel, EmojiPane, emojiPaneHeight, EmojiPopover } from "./Emoji";
import { duePicker } from "../due";
import { closeHistory, historyShown, moveVersion, restoreSelected } from "../history";
import { HistoryView } from "./HistoryView";
import { Icon, type IconName } from "./icons";
import { fadeTo, springConfig } from "./motion";
import { NoteList, noteListHeight } from "./NoteList";
import { dictateIntoNote, Paper, toggleTaskAtCaret } from "./Paper";
import { HintDivider, KeyHint, Keycaps } from "./parts";
import { PushButton } from "./controls";
import {
  cancelVoice,
  fieldSink,
  forgetHold,
  holdKeyDown,
  holdKeyUp,
  listening,
  listeningByHold,
  listeningLang,
  speechAvailable,
  startVoice,
  switchVoiceLanguage,
  toggleVoice,
} from "../voice";
import { Breathing, LanguageTag, MicButton } from "./Voice";
import { openSettings } from "./Settings";
import { readyUpdate, restartToUpdate } from "../updates";
import { fade } from "./themes";
import { tn } from "../i18n";
import { keyCaps, T, materialEdge, materialFill, materialStyle } from "./tokens";
import { TodoView, todoViewHeight } from "./TodoView";

/** The window: as large as the panel grows (a note open), with room for its shadow. */
const WINDOW = { width: T.size.editorWidth + T.size.windowMargin * 2, height: T.size.editorHeight + T.size.windowMargin * 2 };

/** Where the panel's window goes: centered on the primary display, its top a sixth of the way down. */
function placement(list: readonly Display[]) {
  const display = list.find((d) => d.primary) ?? list[0];
  if (!display) return null;
  const { origin, size } = display.bounds;
  return {
    x: Math.round(origin.x + (size.width - WINDOW.width) / 2),
    y: Math.round(origin.y + size.height * T.size.panelTop - T.size.windowMargin),
  };
}

/** How tall the panel is in each stage (the list grows with its rows up to `T.size.listRows` and the date groups'
 * headers among them, then scrolls; filtering does not animate). */
const emptyHeight = 150;
let shownSize = { width: T.size.panelWidth, height: T.size.field };
const panelSize = computed(() => {
  const s = stage();
  // Hiding keeps the size it had: the panel fades out as it was, never snapping to another shape on the way.
  if (s === "hidden") return shownSize;
  shownSize = visibleSize(s);
  return shownSize;
});
function visibleSize(s: Exclude<ReturnType<typeof stage>, "hidden">) {
  if (s === "editor" || (s === "list" && historyShown())) return { width: T.size.editorWidth, height: T.size.editorHeight };
  if (s === "capsule") return { width: T.size.panelWidth, height: T.size.field };
  // "Set Emoji…" from the list: the emoji picker in the list's place, its own height.
  const body = emojiInPanel()
    ? emojiPaneHeight
    : todoMode()
      ? todoViewHeight(todoItems())
      : listRows().length
        ? noteListHeight()
        : emptyHeight;
  return { width: T.size.panelWidth, height: T.size.field + body + T.size.footer };
}

/**
 * The action panel's place in the window: at the panel's bottom right, above the footer (Raycast's). Its top
 * keeps clear of the window's edge, so a tall panel over a short list reaches below the list.
 */
function actionsPlace(all: readonly Action[]) {
  const size = panelSize();
  const panelLeft = (WINDOW.width - size.width) / 2;
  const bottom = T.size.windowMargin + size.height - (stage() === "editor" || historyShown() ? T.size.inset : T.size.footer + 6);
  return {
    left: panelLeft + size.width - T.size.actionsWidth - 8,
    top: Math.max(T.size.windowMargin + 8, bottom - actionsHeight(all)),
  };
}

/**
 * The action panel reaches up into the search field (a row's many actions over a short list): the field's microphone,
 * which its top edge would cut across, steps aside while it is open.
 */
const actionsOverField = computed(() => {
  const target = actionsTarget();
  return target !== null && actionsPlace(filteredActions(target, "")).top < T.size.windowMargin + T.size.field;
});

/** Whether the panel's window has the keyboard focus: only then is a held ⌥ its. */
const panelFocused = signal(false);

/** The panel's window. It stays open once summoned and shows or hides, so the next summon is instant. */
export function PanelWindow() {
  let win: WindowRef | undefined;
  const everShown = signal(false);
  const opacity = createAnimatedValue(0);
  const lift = createAnimatedValue(0);
  const scale = createAnimatedValue(1);

  // Summoned: the window goes where the user looks, the capsule pops in. Dismissed: it fades, then the window hides.
  effect(() => {
    const showing = stage() !== "hidden";
    untracked(() => {
      if (showing) {
        everShown.set(true);
        // Invisible first, then shown: the window's first frame is never last time's panel.
        opacity.set(0);
        const at = placement(displays());
        if (win) {
          if (at) win.setBounds({ origin: at });
          win.show();
          win.focus();
        }
        if (reduceMotion()) {
          lift.set(0);
          scale.set(1);
          fadeTo(opacity, 1, 160);
        } else {
          lift.set(-16);
          scale.set(0.9);
          Animated.parallel([
            Animated.timing(opacity, { toValue: 1, duration: 160, easing: "easeOut" }),
            Animated.spring(lift, { toValue: 0, ...springConfig(T.spring.summon) }),
            Animated.spring(scale, { toValue: 1, ...springConfig(T.spring.summon) }),
          ]).start();
        }
      } else if (win) {
        // Hidden while dictating into the field or a note: what was said goes with it.
        if (!cancelVoice("field")) cancelVoice("editor");
        forgetHold();
        const closing = win;
        void Animated.timing(opacity, { toValue: 0, duration: 120, easing: "easeIn" })
          .start()
          .then(() => {
            if (untracked(stage) === "hidden") closing.hide();
          });
      }
    });
  });

  return (
    <If when={everShown()}>
      <Window
        id="panel"
        kind="popup"
        title="Jot"
        ref={(r) => {
          const first = !win;
          win = r;
          // The first summon makes the window, after the effect above ran without one: a new window only asks
          // macOS to bring Jot forward, and an accessory app is often turned down, leaving the keyboard in the
          // app in front. Take it, as every later summon does, and put the caret in the field.
          if (first && r && untracked(stage) !== "hidden") {
            r.focus();
            focusRequest.set({ target: "field" });
          }
        }}
        defaultSize={{ width: WINDOW.width, height: WINDOW.height }}
        defaultPosition={placement(untracked(displays)) ?? "center"}
        transparent
        shadow={false}
        // The window is as large as the panel grows; around the panel it is empty, and a press there goes to the
        // window below (the panel then loses the focus and hides), as a press anywhere else outside it does.
        pointerEvents="box-none"
        // Escape steps back (note → list → hidden) and losing the focus hides the panel,
        // keeping its window: both are the app's, below.
        closeOnEscape={false}
        closeOnBlur={false}
        onFocusChange={({ focused }) => {
          panelFocused.set(focused);
          if (focused) return;
          forgetHold();
          // The system's microphone prompt takes the focus the first time: the panel stays for it.
          if (!untracked(listening)) dismiss();
        }}
      >
        <View class="flex-1 items-center" style={{ paddingTop: T.size.windowMargin, backgroundColor: "transparent", pointerEvents: "box-none" }}>
          <Panel opacity={opacity} lift={lift} scale={scale} />
          <If when={actionsTarget()}>
            {(target) => <ActionPanel {...actionsPlace(filteredActions(target(), ""))} returnFocus={actionsReturn()} />}
          </If>
          <DuePicker />
          <EmojiPopover />
        </View>
      </Window>
    </If>
  );
}

function Panel(props: { opacity: AnimatedValue; lift: AnimatedValue; scale: AnimatedValue }) {
  const editing = () => stage() === "editor";
  const expanded = () => stage() === "list" || stage() === "editor";
  const radius = () => (stage() === "capsule" ? T.radius.capsule : T.radius.panel);
  const fieldFocused = signal(true);

  // Escape: one step back. ⌘↩: tick the caret's task, tick the selected to-do, or make a note of the query (with
  // the note's text focused, the note's own ⌘↩ comes before the editor's and this one: app/ui/Paper.tsx).
  keymap.bind(
    {
      // Escape while dictating takes back what was said; otherwise one step back (out of a note's history first).
      escape: () => {
        if (cancelVoice("field") || cancelVoice("editor")) return;
        if (untracked(historyShown)) closeHistory();
        else back();
      },
      // ⌘,: the settings, as in every Mac app (the panel hides as the settings window takes the focus).
      "mod+,": () => openSettings(),
      // ⌘K: the row's actions (Raycast's action panel); again, it closes.
      [T.keys.actions]: () => {
        if (untracked(editingInPlace) || untracked(duePicker) || untracked(historyShown)) return;
        toggleActions(untracked(stage) === "editor" && !untracked(fieldFocused) ? "editor" : "field");
      },
      // The action panel, open, closes first: what ⌘↩ does is one of its items.
      "mod+enter": () => {
        if (untracked(historyShown)) return;
        if (untracked(actionsTarget)) closeActions();
        if (untracked(stage) === "editor" && !untracked(fieldFocused)) toggleTaskAtCaret();
        else if (untracked(todoMode)) checkSelected();
        else createFromQuery();
      },
    },
    { when: "always" },
  );
  // ⌘L while dictating (into the field or the note): the next language, the words so far kept.
  effect(() => {
    if (!listening()) return;
    const stop = keymap.bind({ "mod+l": () => void switchVoiceLanguage() }, { when: "always" });
    return stop;
  });
  // The actions' own keys, with the action panel closed too. Ctrl+D (Windows, Linux) stays the note text's
  // "select the next occurrence" while the text has the focus; macOS's ⌃X is no text key.
  effect(() => {
    if (editingInPlace() || duePicker() || historyShown()) return;
    const inText = editing() && !fieldFocused();
    const keys = actionShortcuts().filter((k) => !(inText && k === T.keys.trashShortcut && !T.keys.trashInText));
    const stop = keymap.bind(Object.fromEntries(keys.map((k) => [k, () => runShortcut(k)])), { when: "always" });
    return stop;
  });
  // ⌘Z takes the last trashed note back while "Moved to the trash" shows, and what ⌥↩ filed while "Added to
  // Inbox" does; then it is the field's undo again.
  effect(() => {
    if (!trashed().length || editing() || editingInPlace() || historyShown()) return;
    const stop = keymap.bind(T.keys.undoShortcut, () => undoTrash(), { when: "always" });
    return stop;
  });
  effect(() => {
    if (!filedQuery() || trashed().length || editing() || editingInPlace()) return;
    const stop = keymap.bind(T.keys.undoShortcut, () => undoFiled(), { when: "always" });
    return stop;
  });
  // ⌥↩ in the field files what is typed (the to-do view's word excepted, `fileQuery`); the note's text keeps the
  // key, and so do a title being renamed, the reminder time picker and dictation.
  effect(() => {
    if (editingInPlace() || duePicker() || listening()) return;
    if (editing() && !fieldFocused()) return;
    const stop = keymap.bind(
      T.keys.file,
      () => {
        if (untracked(actionsTarget)) closeActions();
        fileQuery();
      },
      { when: "always" },
    );
    return stop;
  });
  // The arrow keys move the selection, except in the note's text, where they move the caret, a title being
  // renamed, and the action panel's and the reminder time picker's own lists.
  effect(() => {
    if (editingInPlace() || actionsTarget() || duePicker() || historyShown()) return;
    if (editing() && !fieldFocused()) return;
    const stop = keymap.bind({ up: () => move(-1), down: () => move(1) }, { when: "always", repeat: true });
    return stop;
  });
  // In a note's history the arrows step through its versions.
  effect(() => {
    if (!historyShown()) return;
    const stop = keymap.bind({ up: () => moveVersion(-1), down: () => moveVersion(1) }, { when: "always", repeat: true });
    return stop;
  });

  // Holding ⌥: into the open note when it has the focus, else into the field.
  const beginHold = () =>
    untracked(stage) === "editor" && !untracked(fieldFocused)
      ? dictateIntoNote({ byHold: true })
      : startVoice("field", fieldSink(), { byHold: true });
  // The keys of Jot's windows, whatever has the focus in them (the field, the note): the panel's while it has it.
  Summon.onAppKey("option", (e) => {
    if (!untracked(panelFocused)) return;
    if (e.down) holdKeyDown(e, beginHold);
    else holdKeyUp(e);
  });

  return (
    <View
      testID="panel"
      class={`${materialFill()} ${materialEdge()} ${fade()}`}
      style={{
        ...materialStyle(),
        width: panelSize().width,
        height: panelSize().height,
        borderRadius: radius(),
        borderCurve: "continuous",
        overflow: "hidden",
        boxShadow: [{ x: 0, y: 18, blur: 48, color: token("glass-shadow") }],
        opacity: props.opacity,
        transform: [{ translateY: props.lift }, { scale: props.scale }],
      }}
    >
      <Field onFocusChange={(focused) => fieldFocused.set(focused)} />
      <If when={expanded()}>
        {/* A note's history hides what is under it rather than closing it: the open note keeps its text and its undo. */}
        <View class="flex-1" style={{ display: historyShown() ? "none" : "flex", flexDirection: "column" }}>
          <If
            when={emojiInPanel()}
            else={
              <If
                when={todoMode()}
                else={
                  <View class="flex-1 flex-row">
                    <View style={{ width: editing() ? T.size.sidebar : T.size.panelWidth - 2 }}>
                      <If when={listRows().length > 0 || query().trim()} else={<EmptyNotes />}>
                        <NoteList compact={editing()} />
                      </If>
                    </View>
                    <If when={editing()}>
                      <View class="flex-1" style={{ paddingLeft: T.size.inset * 2, paddingRight: T.size.inset, paddingBottom: T.size.inset }}>
                        <Paper />
                      </View>
                    </If>
                  </View>
                }
              >
                <View class="flex-1">
                  <TodoView />
                </View>
              </If>
            }
          >
            <EmojiPane />
          </If>
        </View>
        <If when={historyShown()}>
          <HistoryView />
        </If>
        <If when={!editing() && !historyShown()}>
          <Footer />
        </If>
      </If>
    </View>
  );
}

/** The search field: what is typed searches, and Return makes a note of it when nothing matches. */
function Field(props: { onFocusChange: (focused: boolean) => void }) {
  let input: InputRef | undefined;
  effect(() => {
    const request = focusRequest();
    if (request.target === "field") input?.focus();
  });
  const hearing = () => listening() === "field";
  return (
    <View class="flex-row items-center" style={{ height: T.size.field, gap: 12, paddingLeft: 22, paddingRight: speechAvailable() ? 16 : 22 }}>
      <View class="items-center justify-center" style={{ width: 20, height: 20 }}>
        <If when={hearing()} else={<Icon name="search" size={20} tint={token("glass-muted")} />}>
          <Breathing testID="voice-pulse" size={22} color={token("primary")} accessibilityLabel={t("voice.listening")} />
        </If>
      </View>
      <Input
        testID="search"
        ref={(r) => {
          input = r;
        }}
        class="flex-1 text-glass-fg"
        style={{ fontSize: T.type.field, backgroundColor: "transparent" }}
        value={query()}
        placeholder={hearing() ? t("voice.listening") : t("search.placeholder")}
        accessibilityLabel={t("search.label")}
        autoFocus
        autoCorrect={false}
        autoCapitalize="none"
        submitBehavior="submit"
        onChange={({ value }) => setQuery(value)}
        onSubmit={() => (untracked(historyShown) ? restoreSelected() : activate())}
        onFocus={() => props.onFocusChange(true)}
        onBlur={() => props.onFocusChange(false)}
      />
      <If when={hearing()}>
        <View class="flex-row items-center" style={{ gap: 12 }}>
          <If when={listeningLang()}>{(lang) => <LanguageTag testID="voice-lang" lang={lang()} surface="glass" />}</If>
          <KeyHint label={t("voice.cancel")} keys={T.keys.esc} />
        </View>
      </If>
      <If when={speechAvailable() && !actionsOverField()}>
        <MicButton
          testID="voice-mic"
          active={hearing()}
          label={hearing() ? t("voice.stop") : t("voice.start")}
          tint={token("glass-muted")}
          hoverClass="hover:bg-glass-hover"
          onPress={() => {
            toggleVoice("field", fieldSink);
            input?.focus();
          }}
        />
      </If>
    </View>
  );
}

/** No notes yet: what to do first, and the settings' AI page, where an AI app is connected to write them too. */
function EmptyNotes() {
  return (
    <View testID="empty" class="items-center justify-center" style={{ height: emptyHeight, gap: 6, paddingHorizontal: 32 }}>
      <Text class="font-semibold text-glass-fg" style={{ fontSize: T.type.row }}>
        {t("empty.title")}
      </Text>
      <Text class="text-glass-muted text-center" style={{ fontSize: T.type.snippet }}>
        {t("empty.first", { keys: T.keys.enter.join(" ") })}
      </Text>
      <Button
        testID="empty-connect-ai"
        onPress={() => openSettings("ai")}
        class="items-center justify-center bg-glass-fg/5 border border-glass-fg/10 hover:bg-glass-fg/10 active:opacity-70"
        style={{ marginTop: 6, height: FOOTER_CONTROL, paddingHorizontal: 12, borderRadius: FOOTER_CONTROL / 2 }}
      >
        <Text class="text-glass-fg" style={{ fontSize: T.type.snippet, numberOfLines: 1 }}>
          {t("empty.connect_ai")}
        </Text>
      </Button>
    </View>
  );
}

/**
 * Raycast's footer, floating on the glass with no rule above it: on the left a round button to the settings (with
 * a notice or "Copied" beside it while one shows, else a downloaded update's restart), on the right a capsule of what
 * Return does to the row in focus and the action panel's key, each pressable. While dictating, how it ends; after a
 * note went to the trash, "Moved to the Trash" with Undo; after ⌥↩ filed the query, where it went with Undo.
 */
function Footer() {
  const message = () => folderError() ?? notice();
  return (
    <View
      testID="footer"
      class={`flex-row items-center ${fade()}`}
      style={{ height: T.size.footer, gap: 10, paddingHorizontal: FOOTER_INSET }}
    >
      <If
        when={listening()}
        else={
          <If
            when={trashed().length > 0}
            else={
              <If when={filedQuery()} else={<FooterBar />}>
                {(filed) => <UndoBar id="filed" icon="check" message={filed().message} countdown={filedCountdown} onUndo={() => undoFiled()} />}
              </If>
            }
          >
            <UndoBar
              id="trash"
              icon="trash"
              message={tn("trash.moved", trashed().length, { title: trashed()[trashed().length - 1]?.title ?? "", more: trashed().length - 1, bin: binName() })}
              countdown={trashCountdown}
              onUndo={() => undoTrash()}
            />
          </If>
        }
      >
        {/* Dictating: how it ends (let go of ⌥, or press the microphone again), and how it is taken back; a failure says why. */}
        <View class="flex-1 flex-row items-center" style={{ gap: 12, paddingLeft: 10 }}>
          <If
            when={message()}
            else={
              <>
                <If
                  when={listeningByHold()}
                  else={
                    <Text class="text-glass-fg" style={{ fontSize: T.type.meta }}>
                      {t("voice.finish_press")}
                    </Text>
                  }
                >
                  <KeyHint label={t("voice.finish_release")} keys={[T.keys.summonCaps[0]]} main />
                </If>
                <HintDivider />
                <KeyHint label={t("voice.cancel")} keys={T.keys.esc} />
                <View class="flex-1" />
              </>
            }
          >
            {(m) => (
              <Text testID="notice" class="text-late" style={{ numberOfLines: 1, fontSize: T.type.meta, flexShrink: 1 }}>
                {m()}
              </Text>
            )}
          </If>
        </View>
      </If>
    </View>
  );
}

/** The footer as it usually is: the settings' button with a notice, "Copied" or a ready update beside it, and the capsule of actions. */
function FooterBar() {
  const message = () => folderError() ?? notice();
  return (
    <>
      <Button
        testID="footer-settings"
        accessibilityLabel={t("tray.settings")}
        onPress={() => openSettings()}
        class="items-center justify-center bg-glass-fg/5 border border-glass-fg/10 hover:bg-glass-fg/10 active:opacity-70"
        style={{ width: FOOTER_CONTROL, height: FOOTER_CONTROL, borderRadius: FOOTER_CONTROL / 2, flexShrink: 0 }}
      >
        <Icon name="gear" size={16} tint={token("glass-muted")} />
      </Button>
      <If
        when={message()}
        else={
          <If when={flash()} else={<UpdateReady />}>
            {(f) => (
              <Text testID="footer-status" class="text-glass-muted" style={{ numberOfLines: 1, fontSize: T.type.meta, flexShrink: 1 }}>
                {f()}
              </Text>
            )}
          </If>
        }
      >
        {(m) => (
          <Text testID="notice" class="text-late" style={{ numberOfLines: 1, fontSize: T.type.meta, flexShrink: 1 }}>
            {m()}
          </Text>
        )}
      </If>
      <View class="flex-1" />
      <View
        testID="footer-actions"
        class="flex-row items-center bg-glass-fg/5 border border-glass-fg/10"
        style={{ height: FOOTER_CONTROL, gap: 2, paddingHorizontal: 3, borderRadius: Math.min(T.radius.chip, FOOTER_CONTROL / 2), flexShrink: 0 }}
      >
        <If when={primaryAction()}>
          {(primary) => <FooterAction testID="footer-primary" label={primary().label} keys={primary().keys} main onPress={() => primary().run()} />}
        </If>
        <If when={fileFromFooter()}>
          {(file) => <FooterAction testID="footer-file" label={file().label} keys={file().keys} onPress={() => file().run()} />}
        </If>
        <FooterAction testID="footer-actions-key" label={t("keys.actions")} keys={keyCaps(T.keys.actions)} onPress={() => toggleActions()} />
      </View>
    </>
  );
}

/** The footer's controls' height (the round button, the capsule) and their inset from the panel's edges: the capsule's corners follow the panel's. */
const FOOTER_CONTROL = 32;
const FOOTER_INSET = 8;

/**
 * A downloaded update, quietly: a dot in the accent and "Update ready · Restart", pressable, beside the settings'
 * button. Nothing else asks for the restart; quitting Jot installs it too (app/updates.ts).
 */
function UpdateReady() {
  return (
    <If when={readyUpdate()}>
      {(ready) => (
        <Button
          testID="footer-update"
          accessibilityLabel={t("update.restart_to", { version: ready().version })}
          onPress={() => void restartToUpdate()}
          class="flex-row items-center hover:bg-glass-fg/7 active:opacity-70"
          style={{ height: FOOTER_CONTROL - 8, gap: 6, paddingHorizontal: 8, borderRadius: Math.min(T.radius.chip, (FOOTER_CONTROL - 8) / 2), flexShrink: 1 }}
        >
          <View class="bg-primary" style={{ width: 6, height: 6, borderRadius: 3 }} />
          <Text class="text-glass-muted" style={{ numberOfLines: 1, fontSize: T.type.meta, flexShrink: 1 }}>
            {t("update.ready_short")}
          </Text>
        </Button>
      )}
    </If>
  );
}

/** One of the footer capsule's actions, pressable: its name, then its keys, on a soft plate on hover. */
function FooterAction(props: { label: string; keys: readonly string[]; main?: boolean; onPress: () => void; testID?: string }) {
  return (
    <Button
      testID={props.testID}
      accessibilityLabel={props.label}
      onPress={props.onPress}
      class="flex-row items-center hover:bg-glass-fg/7 active:opacity-70"
      style={{ height: FOOTER_CONTROL - 8, paddingHorizontal: 8, borderRadius: Math.min(T.radius.chip, (FOOTER_CONTROL - 8) / 2) }}
    >
      <KeyHint label={props.label} keys={props.keys} main={props.main} />
    </Button>
  );
}

/**
 * Something just done, in the footer's place, with Undo (the design's undo state): "Moved to the trash" and its
 * title, or where ⌥↩ filed the query ("Added to Inbox"); Undo with its keys, and a hairline along the bottom that
 * runs out with the time left to undo. `id` names its parts for tests (`trash-bar`, `trash-message`, `trash-undo`).
 */
function UndoBar(props: { id: string; icon: IconName; message: string; countdown: () => number; onUndo: () => void }) {
  const left = createAnimatedValue(0);
  // The hairline runs out with the time left; with reduced motion it stays whole (no motion), and the app is
  // quiet meanwhile.
  effect(() => {
    props.countdown();
    untracked(() => {
      left.set(0);
      if (reduceMotion()) return;
      Animated.timing(left, { toValue: -T.size.panelWidth, duration: T.timing.undoFor, easing: "linear" }).start();
    });
  });
  return (
    <View testID={`${props.id}-bar`} class="flex-1 flex-row items-center" style={{ gap: 10, height: "100%", paddingLeft: 10, paddingRight: 4 }}>
      <Icon name={props.icon} size={15} tint={token("glass-fg")} opacity={0.7} />
      <Text testID={`${props.id}-message`} class="text-glass-fg" style={{ numberOfLines: 1, fontSize: T.type.meta, flexShrink: 1 }}>
        {props.message}
      </Text>
      <View class="flex-1" />
      <PushButton testID={`${props.id}-undo`} label={t("trash.undo")} primary onPress={props.onUndo} />
      <Keycaps keys={T.keys.undo} />
      <View
        class="absolute bg-primary"
        style={{ left: -FOOTER_INSET, bottom: 0, width: T.size.panelWidth, height: 2, transform: [{ translateX: left }], pointerEvents: "none" }}
      />
    </View>
  );
}
