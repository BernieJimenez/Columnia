import { useCallback, useRef, useState } from "react";

import { useDismissablePanel } from "../useDismissablePanel";
import { Icon, type IconName } from "./Icon";

export interface MoreMenuGroup<Id extends string> {
  title: string;
  items: readonly { id: Id; label: string; icon: IconName }[];
}

/** «Más»: the one place for everything outside the three steps. */
export function MoreMenu<Id extends string>({
  groups,
  disabled,
  onSelect,
}: {
  groups: readonly MoreMenuGroup<Id>[];
  /** Unavailable entries keep their place (aria-disabled) and point to the busy reason. */
  disabled: (id: Id) => boolean;
  onSelect: (id: Id) => void;
}) {
  const [open, setOpen] = useState(false);
  const detailsRef = useRef<HTMLDetailsElement>(null);
  const close = useCallback(() => setOpen(false), []);
  useDismissablePanel(open, close, detailsRef);
  return (
    <details className="more-menu" ref={detailsRef} open={open}>
      <summary
        onClick={(event) => {
          event.preventDefault();
          setOpen((current) => !current);
        }}
      >
        Más
      </summary>
      <div className="more-menu__panel">
        {groups.map((group) => (
          <div key={group.title} role="group" aria-label={group.title}>
            <p aria-hidden="true">{group.title}</p>
            {group.items.map((item) => {
              const blocked = disabled(item.id);
              return (
                <button
                  key={item.id}
                  type="button"
                  aria-disabled={blocked || undefined}
                  aria-describedby={blocked ? "busy-reason" : undefined}
                  onClick={() => {
                    if (blocked) return;
                    // A dialog opened from here gives the focus back to the summary, which stays.
                    detailsRef.current?.querySelector("summary")?.focus();
                    setOpen(false);
                    onSelect(item.id);
                  }}
                >
                  <Icon name={item.icon} />{item.label}
                </button>
              );
            })}
          </div>
        ))}
      </div>
    </details>
  );
}
