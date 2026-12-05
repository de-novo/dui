import { Combobox } from "@base-ui/react/combobox";
import { ChevronsUpDown, Search } from "lucide-react";
import { useId, useMemo, useState } from "react";
import { useI18n } from "../../i18n/LocaleContext";
import type { Model } from "./modelDocument";
import type { SourceInputs } from "./sourceInputs";
import {
  activeSourceStateOption,
  sourceStateMatches,
  sourceStateOptions,
  type SourceStateOption,
} from "./stateOptions";

function StateMarker({ option }: { option: SourceStateOption | undefined }) {
  const { t } = useI18n();
  const id = useId();
  const [open, setOpen] = useState(false);
  if (option?.kind !== "mock") return null;
  const measured = option.measured === true;
  return (
    <span className="source-mock-marker" data-open={open ? "true" : undefined}>
      <button
        type="button"
        data-measured={measured ? "true" : undefined}
        aria-describedby={id}
        aria-expanded={open}
        onKeyDown={(event) => event.stopPropagation()}
        onClick={(event) => {
          event.stopPropagation();
          setOpen((value) => !value);
        }}
      >
        {measured ? "measured" : "mock"}
      </button>
      <span className="source-mock-tooltip" role="tooltip" id={id}>
        <strong>{measured ? t.sourceStateMeasuredProvenance : t.sourceStateMockProvenance}</strong>
        {option.provenance.length > 0 ? (
          option.provenance.map((line) => (
            <span key={`${line.input}\n${line.text}`}>
              {option.provenance.length > 1 && <code>{line.inputLabel}</code>}
              {line.text}
            </span>
          ))
        ) : (
          <span>
            {measured ? t.sourceStateMeasuredNoProvenance : t.sourceStateMockNoProvenance}
          </span>
        )}
      </span>
    </span>
  );
}

export function SourceStatePicker({
  model,
  inputs,
  component,
  requestedState,
  screenName,
  onSelect,
  fill = false,
}: {
  model: Model | undefined;
  inputs: SourceInputs | undefined;
  component: string | undefined;
  requestedState: string | null;
  screenName: string;
  onSelect: (state: string) => void;
  fill?: boolean;
}) {
  const { t } = useI18n();
  const choices = useMemo(
    () => sourceStateOptions(model, inputs, component),
    [model, inputs, component],
  );
  const active = activeSourceStateOption(choices, requestedState);
  const optionByValue = useMemo(
    () => new Map((choices?.options ?? []).map((item) => [item.value, item])),
    [choices],
  );
  const comboGroups = useMemo(
    () =>
      (choices?.groups ?? []).map((group) => ({
        id: group.id,
        kind: group.kind,
        inputLabel: group.inputLabel,
        items: group.items.map((item) => item.value),
      })),
    [choices],
  );
  if (!choices) return null;
  const label = `${t.sourceStateLabel}: ${screenName}`;
  const groupLabel = (group: (typeof comboGroups)[number]) =>
    group.kind === "declared"
      ? t.sourceStateDeclaredGroup
      : group.kind === "combined"
        ? t.sourceStateCombinedGroup
        : group.inputLabel;
  return (
    <span
      className={"source-state-picker" + (fill ? " source-state-picker-fill" : "")}
      data-mock-active={active?.kind === "mock" ? "true" : undefined}
    >
      <Combobox.Root
        items={comboGroups}
        value={active?.value ?? null}
        onValueChange={(value) => {
          if (typeof value === "string") onSelect(value);
        }}
        itemToStringLabel={(value) => optionByValue.get(value)?.label ?? String(value)}
        isItemEqualToValue={(a, b) => a === b}
        filter={(value, query) => sourceStateMatches(optionByValue.get(value), query)}
      >
        <Combobox.Trigger
          className="source-state-trigger nodrag nopan"
          aria-label={label}
          title={active?.value}
          onClick={(event) => event.stopPropagation()}
          onKeyDown={(event) => event.stopPropagation()}
          onPointerDown={(event) => event.stopPropagation()}
        >
          <Combobox.Value placeholder={t.sourceStateLabel} />
          <Combobox.Icon>
            <ChevronsUpDown aria-hidden="true" />
          </Combobox.Icon>
        </Combobox.Trigger>
        <Combobox.Portal>
          <Combobox.Positioner className="source-state-positioner" align="start" sideOffset={4}>
            <Combobox.Popup
              className="source-state-popup"
              aria-label={label}
              onClick={(event) => event.stopPropagation()}
            >
              <span className="source-state-search">
                <Search aria-hidden="true" />
                <Combobox.Input
                  aria-label={t.sourceStateSearchLabel}
                  placeholder={t.sourceStateSearchPlaceholder}
                />
              </span>
              <Combobox.Empty>
                <span className="source-state-empty">{t.sourceStateNoMatches}</span>
              </Combobox.Empty>
              <Combobox.List className="source-state-list">
                {(group: (typeof comboGroups)[number]) => (
                  <Combobox.Group key={group.id} items={group.items}>
                    <Combobox.GroupLabel className="source-state-group-label">
                      {groupLabel(group)}
                    </Combobox.GroupLabel>
                    <Combobox.Collection>
                      {(value: string) => {
                        const item = optionByValue.get(value);
                        if (!item) return null;
                        return (
                          <Combobox.Item key={value} value={value} className="source-state-item">
                            <span className="source-state-item-copy">
                              <span>{item.label}</span>
                              <small>
                                {item.kind === "default"
                                  ? inputs?.defaultState
                                    ? t.sourceStateDeclaredDefault
                                    : t.sourceStateFirstVisit
                                  : item.kind === "declared"
                                    ? t.sourceStateDeclaredState
                                    : item.inputLabel}
                              </small>
                            </span>
                            {item.kind === "mock" && (
                              <span
                                className="source-state-item-mock"
                                data-measured={item.measured ? "true" : undefined}
                              >
                                {item.measured ? "measured" : "mock"}
                              </span>
                            )}
                          </Combobox.Item>
                        );
                      }}
                    </Combobox.Collection>
                  </Combobox.Group>
                )}
              </Combobox.List>
            </Combobox.Popup>
          </Combobox.Positioner>
        </Combobox.Portal>
      </Combobox.Root>
      <StateMarker option={active} />
    </span>
  );
}
