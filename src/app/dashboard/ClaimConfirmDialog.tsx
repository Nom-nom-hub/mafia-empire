import { CircleAlert, MapPin, X } from "lucide-react";

export interface ClaimConfirmDistrict {
  id: string;
  name: string;
  controllerName: string;
  claimCostDisplay: string;
  controlledByPlayer: boolean;
}

export interface ClaimConfirmDialogProps {
  district: ClaimConfirmDistrict;
  busy: boolean;
  error: string | null;
  onCancel: () => void;
  onConfirm: () => void;
}

/** Confirm dialog for one district claim. Always states the exact cost. */
export function ClaimConfirmDialog({
  district,
  busy,
  error,
  onCancel,
  onConfirm,
}: ClaimConfirmDialogProps) {
  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-[rgba(0,0,0,0.72)] p-4"
      role="presentation"
      onClick={() => {
        if (!busy) {
          onCancel();
        }
      }}
    >
      <div
        className="panel-gold w-full max-w-[460px] p-4"
        role="dialog"
        aria-modal="true"
        aria-label="Confirm district claim"
        onClick={(event) => event.stopPropagation()}
      >
        <div className="flex items-start justify-between gap-3">
          <div className="flex items-start gap-2.5">
            <div className="flex h-[38px] w-[38px] shrink-0 items-center justify-center rounded-[5px] border border-crimson-line bg-[rgba(178,34,52,0.14)]">
              <MapPin size={19} strokeWidth={1.75} className="text-crimson-bright" aria-hidden />
            </div>
            <div>
              <h2 className="text-[17px] font-bold leading-[22px] text-gold-bright">
                Claim {district.name}?
              </h2>
              <p className="mt-0.5 text-[11.5px] text-ink-3">This action moves control at once.</p>
            </div>
          </div>
          <button
            type="button"
            className="icon-btn h-7 w-7"
            aria-label="Close claim dialog"
            disabled={busy}
            onClick={onCancel}
          >
            <X size={15} strokeWidth={2} aria-hidden />
          </button>
        </div>

        <div className="mt-3 rounded-[5px] border border-gold-line bg-[rgba(210,165,72,0.10)] px-3 py-2.5">
          <div className="label-caps text-[9.5px] text-gold">Claim cost</div>
          <div className="tabular mt-0.5 text-[22px] font-bold leading-[28px] text-cash">
            {district.claimCostDisplay}
          </div>
          <p className="mt-1 text-[11.5px] leading-[16px] text-ink-2">
            The cost leaves your wallet through the ledger and goes to the city account. {district.name}{" "}
            moves from {district.controllerName} to your crew with a 100% control share.
          </p>
        </div>

        <ul className="mt-2.5 space-y-1 text-[11px] leading-[15px] text-ink-3">
          <li>· One district claim is allowed per tick.</li>
          <li>· Bordering districts your crew controls get +2.5% business opportunity each, capped at 10%.</li>
          <li>· The claim is saved at once and appears in the control history.</li>
        </ul>

        {error ? (
          <div
            className="mt-2.5 flex items-start gap-2 rounded-[5px] border border-crimson-line bg-[rgba(178,34,52,0.12)] px-2.5 py-2 text-[11.5px] leading-[16px] text-crimson-text"
            role="alert"
          >
            <CircleAlert size={14} strokeWidth={2} className="mt-0.5 shrink-0" aria-hidden />
            <span>{error}</span>
          </div>
        ) : null}

        <div className="mt-3.5 flex justify-end gap-2">
          <button
            type="button"
            className="btn btn-secondary h-[34px] px-3.5 text-[12px]"
            disabled={busy}
            onClick={onCancel}
          >
            Cancel
          </button>
          <button
            type="button"
            className="btn btn-gold h-[34px] px-3.5 text-[12px] font-bold"
            disabled={busy}
            onClick={onConfirm}
          >
            {busy ? "Claiming…" : `Confirm claim · ${district.claimCostDisplay}`}
          </button>
        </div>
      </div>
    </div>
  );
}
