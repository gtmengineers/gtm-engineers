/**
 * The GTM kit: the chat-first frame (agents · chat · artifacts), the chat bubbles, decision and step
 * blocks, and the shared data pieces. Built on BoardUI's components and tokens (MIT); BoardUI's lime is never used.
 */
export { AgentFrame, FrameHeader, useFrame, DEFAULT_LINKS, type FrameArtifact, type FrameLink, type FrameState, type FrameTeam } from "./frame";
export { DecisionBar, DecisionCard, type DecisionProps, type DecisionState } from "./decision";
export { ChartCard, DataTable, StatCard, StatGrid, type BulkAction, type Column, type Series, type StatProps } from "./data";
export { ConnectState, EmptyState, EvidenceDrawer, FilterBar, MultiSelect, PickerGrid, StepTabs, type PickItem, type StepDef } from "./parts";
export { BehindProvider, Delta, Logo, Money, Num, PersonAvatar, SourceTag, Status, type BehindRow, type Tone } from "./status";
export { BareIcon, Block, BlockLead, DecisionBlock, PanelRow, PanelSection, StepsBlock, useWorkspace, type DecisionBlockState } from "./agent";
export { AgentAvatar, AgentMsg, afterYou, ChatLog, chatLog, agentFace, blobFor, DayChip, EmptyChat, RunningDot, TINT_AGENT, TINT_SWATCH, WorkCounts, UserMsg, type AgentDef, type AgentFace, type Tint } from "./chat";
export { CardActions, type CardAction } from "./actions";
export { dayPart, Greeting, greetingLine, NeedsList, NeedsList as NeedsCard, PanelHeader, StepLine, type NeedsRow } from "./calm";
export { DEFAULT_ATTACH, PromptBar, type Attached, type AttachItem } from "./prompt-bar";
export { Blob, BLOB_AGENTS, BLOB_PX, BLOB_SIZES, BLOB_STATES, STATE_WORDS, type BlobAgent, type BlobSize, type BlobState } from "./blob";
export { useDraft, useFollow, useKeptScroll } from "./keep";
export { Markdown, markdownHtml } from "./markdown";
export { FrameExtrasContext, GroupFace, type FrameExtras, type SidebarChat } from "./frame";
export { addHints, Hint, HintLayer, hintFor, priceHint, priceLine, term } from "./hint";
export { ProfileCard, type ProfileSpec } from "./profile";
export { Logo as ToolLogoMark, logoFile, Named } from "./logo";
// The 8 shared patterns: agents pass data, the kit draws them.
export { addHowTo, addIntents, addLibraryItems, doItOf, setFlowHelp, stepsOf, addSchedules, addTools, allIntents, allSchedules, scheduleById, type ScheduleEntry, allNotices, allTools, DEFAULT_TIMINGS, LIBRARY_KINDS, libraryItem, libraryItems, notify, onNotices, routeAsk, toolById, type AlertEvents, type AlertRule, type Intent, type LibraryItem, type LibraryKind, type Notice, type ToolDef, type ToolInput } from "./patterns/registry";
export { LibraryView, ListTable, SchedulesView, tableSpecOf } from "./patterns/library";
export { AddMany, type AddManyProps } from "./patterns/add-many";
export { SectionHeader, ThingLine, ThingPage, ThingSection, type ThingPageProps, type ThingTab } from "./patterns/thing";
export { ScheduleEditor, scheduleFrom, scheduleKey, scheduleLine, type Frequency, type ScheduleProps, type ScheduleValue } from "./patterns/schedule";
export { RecipeEditor, spin, type RecipeField, type RecipeProps, type RecipeStep, type RecipeVersion } from "./patterns/recipe";
export { AlertsGroup } from "./patterns/alerts";
export { downloadCsv, toCsv } from "./patterns/csv";
export { ClayTable } from "./table/table";
export type { TableSpec, TCol, TRow, CellIn } from "./table/types";
export { addViews, agentViews, goView, pinView, unpinView, useAgentView, useOpenView, usePins, useViewPlaceholder, type AgentView, type Pin } from "./patterns/pins";
export { ViewFocus } from "./patterns/view-focus";
export { EntityCards, type Entity, type EntityFact } from "./patterns/entities";
export { ResultStats, ResultsLayout, type ResultStat } from "./patterns/results";
// Data: the one way screens read and change data.
export { DataProvider, peekView, preloadArea, runAction, useAction, useList, useThing, useView, type DataResult } from "@/lib/data/hooks";
export { Loaded, ViewSkeleton } from "./patterns/loaded";
export { AuthDivider, AuthShell, BrandMark, CompanyList, EmailForm, GoogleButton, QuietLink, QuietLinks, Resend, TermsLine, type AuthCompany } from "./auth";
// Shared accessibility pieces: live status line, modal dialog, tab arrow keys, undo, confirm in place.
export { ConfirmButton, Dialog, LiveStatus, tabIndexFor, tabKeys, useUndo } from "./a11y";
