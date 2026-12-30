"use client";

import React, { useEffect, useState } from "react";

export interface OreInputProps extends React.InputHTMLAttributes<HTMLInputElement> {
  label?: string;
  hint?: string;
  error?: string;
}

/** 1:1 Bedrock 1.27 TextField (`#313233` fill, 4px `#242425` top recessed shadow, `#6cc349` caret). */
export function OreInput({
  label,
  hint,
  error,
  className = "",
  id,
  ...rest
}: OreInputProps) {
  const [shakeKey, setShakeKey] = useState(0);
  useEffect(() => {
    if (error) setShakeKey((k) => k + 1);
  }, [error]);

  return (
    <label className="block w-full">
      {label && (
        <span className="block mb-1.5 text-sm font-medium" style={{ color: "var(--ore-text-primary)" }}>
          {label}
        </span>
      )}
      <input
        id={id}
        key={error ? `err-${shakeKey}` : "ok"}
        data-invalid={error ? "true" : "false"}
        className={`ore-field-input ${error ? "ore-shake" : ""} ${className}`}
        {...rest}
      />
      {error ? (
        <span className="block mt-1 text-xs" style={{ color: "var(--ore-red-10)" }}>
          {error}
        </span>
      ) : hint ? (
        <span className="block mt-1 text-xs" style={{ color: "var(--ore-text-muted)" }}>
          {hint}
        </span>
      ) : null}
    </label>
  );
}

export interface OreTextareaProps extends React.TextareaHTMLAttributes<HTMLTextAreaElement> {
  label?: string;
  hint?: string;
  error?: string;
}

export function OreTextarea({
  label,
  hint,
  error,
  className = "",
  ...rest
}: OreTextareaProps) {
  return (
    <label className="block w-full">
      {label && (
        <span className="block mb-1.5 text-sm font-medium" style={{ color: "var(--ore-text-primary)" }}>
          {label}
        </span>
      )}
      <textarea
        data-invalid={error ? "true" : "false"}
        className={`ore-field-input py-2.5 ${className}`}
        {...rest}
      />
      {error ? (
        <span className="block mt-1 text-xs" style={{ color: "var(--ore-red-10)" }}>
          {error}
        </span>
      ) : hint ? (
        <span className="block mt-1 text-xs" style={{ color: "var(--ore-text-muted)" }}>
          {hint}
        </span>
      ) : null}
    </label>
  );
}

export interface OreSelectProps extends React.SelectHTMLAttributes<HTMLSelectElement> {
  label?: string;
}

export function OreSelect({ label, className = "", children, ...rest }: OreSelectProps) {
  return (
    <label className="block w-full">
      {label && (
        <span className="block mb-1.5 text-sm font-medium" style={{ color: "var(--ore-text-primary)" }}>
          {label}
        </span>
      )}
      <select className={`ore-field-input ${className}`} {...rest}>
        {children}
      </select>
    </label>
  );
}

export interface OreSwitchProps {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label?: string;
  description?: string;
  disabled?: boolean;
}

/**
 * 1:1 Bedrock 1.27 Switch:
 * - Bottom-aligned 56x26px track (`#8c8d90` OFF / `#3c8527` ON) with crisp pixel `I` & `O` glyphs.
 * - 30x30px 3D beveled thumb standing 4px taller at the top edge.
 * - 5-frame stepped 250ms squash-and-stretch + 1u rebound motion.
 */
export function OreSwitch({
  checked,
  onChange,
  label,
  description,
  disabled = false,
}: OreSwitchProps) {
  const [hasInteracted, setHasInteracted] = useState(false);

  const toggle = () => {
    if (disabled) return;
    setHasInteracted(true);
    onChange(!checked);
  };

  return (
    <div className="flex items-center justify-between gap-4">
      {(label || description) && (
        <div className="min-w-0">
          {label && (
            <div className="text-sm font-medium" style={{ color: "var(--ore-text-primary)" }}>
              {label}
            </div>
          )}
          {description && (
            <div className="text-xs mt-0.5" style={{ color: "var(--ore-text-muted)" }}>
              {description}
            </div>
          )}
        </div>
      )}
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        disabled={disabled}
        onClick={toggle}
        className="ore-switch ore-focus-ring"
      >
        <span className="ore-switch-track" aria-hidden="true">
          <span className="ore-switch-i" />
          <span className="ore-switch-o" />
        </span>
        <span
          aria-hidden="true"
          className={`ore-switch-thumb ${
            hasInteracted
              ? checked
                ? "ore-switch-thumb--on"
                : "ore-switch-thumb--off"
              : ""
          }`}
          style={{
            transform: hasInteracted ? undefined : `translateX(${checked ? 26 : 0}px)`,
          }}
        />
      </button>
    </div>
  );
}

export interface OreCheckboxProps {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label?: string;
  disabled?: boolean;
}

export function OreCheckbox({ checked, onChange, label, disabled = false }: OreCheckboxProps) {
  return (
    <button
      type="button"
      role="checkbox"
      aria-checked={checked}
      disabled={disabled}
      onClick={() => !disabled && onChange(!checked)}
      className="ore-focus-ring inline-flex items-center gap-2.5 cursor-pointer disabled:opacity-50 text-left"
    >
      <span className="ore-checkbox-box" data-checked={checked ? "true" : "false"}>
        {checked && (
          <svg width="12" height="10" viewBox="0 0 12 10" shapeRendering="crispEdges">
            <rect x="0" y="4" width="2" height="2" fill="#ffffff" />
            <rect x="2" y="6" width="2" height="2" fill="#ffffff" />
            <rect x="4" y="8" width="2" height="2" fill="#ffffff" />
            <rect x="6" y="6" width="2" height="2" fill="#ffffff" />
            <rect x="8" y="4" width="2" height="2" fill="#ffffff" />
            <rect x="10" y="2" width="2" height="2" fill="#ffffff" />
          </svg>
        )}
      </span>
      {label && <span className="text-sm text-[#e6e8eb]">{label}</span>}
    </button>
  );
}

export interface OreRadioOption {
  value: string;
  label: string;
}

export function OreRadioGroup({
  options,
  value,
  onChange,
  tone = "green",
}: {
  options: OreRadioOption[];
  value: string;
  onChange: (val: string) => void;
  tone?: "green" | "purple";
}) {
  return (
    <div role="radiogroup" className="flex flex-wrap gap-5">
      {options.map((opt) => {
        const active = opt.value === value;
        return (
          <button
            key={opt.value}
            type="button"
            role="radio"
            aria-checked={active}
            onClick={() => onChange(opt.value)}
            className="ore-focus-ring inline-flex items-center gap-3 cursor-pointer"
          >
            <span
              className="ore-radio-diamond"
              data-checked={active ? "true" : "false"}
              data-tone={tone}
            >
              {active && <span className="block w-[7px] h-[7px] bg-white" />}
            </span>
            <span className="text-sm text-[#e6e8eb]">{opt.label}</span>
          </button>
        );
      })}
    </div>
  );
}

export function OreSlider({
  value,
  min = 0,
  max = 100,
  step = 1,
  onChange,
  label,
  segmented = false,
  valueSuffix = "",
}: {
  value: number;
  min?: number;
  max?: number;
  step?: number;
  onChange: (val: number) => void;
  label?: string;
  segmented?: boolean;
  valueSuffix?: string;
}) {
  const pct = max > min ? ((value - min) / (max - min)) * 100 : 0;

  return (
    <div className="space-y-2 w-full">
      {label && (
        <div className="flex items-center justify-between text-sm">
          <span className="text-white">{label}</span>
          <span className="font-mono text-xs text-[#d0d1d4]">
            {value}
            {valueSuffix}
          </span>
        </div>
      )}
      <div className="relative h-[30px] flex items-center select-none">
        <div
          className="relative w-full h-[12px] overflow-hidden"
          style={{
            backgroundColor: "var(--ore-gray-50)",
            border: "2px solid var(--ore-gray-100)",
          }}
        >
          <div
            style={{
              width: `${pct}%`,
              height: "100%",
              backgroundColor: segmented ? "var(--ore-gold-30)" : "var(--ore-green-50)",
              boxShadow: segmented
                ? "inset 0 2px 0 var(--ore-gold-10)"
                : "inset 0 2px 0 rgba(255,255,255,0.22)",
              transition: "width 120ms ease-out",
            }}
          />
          {segmented && (
            <div className="absolute inset-0 grid grid-cols-10 pointer-events-none">
              {Array.from({ length: 10 }).map((_, idx) => (
                <span
                  key={idx}
                  className={idx < 9 ? "border-r-2 border-[#1e1e1f]" : ""}
                />
              ))}
            </div>
          )}
        </div>
        <div
          aria-hidden="true"
          style={{
            position: "absolute",
            left: `clamp(12px, ${pct}%, calc(100% - 12px))`,
            transform: "translateX(-50%)",
            width: "24px",
            height: "28px",
            border: "2px solid var(--ore-gray-100)",
            backgroundColor: "var(--ore-gray-30)",
            boxShadow:
              "inset 0 -4px 0 0 var(--ore-gray-60), inset 0 2px 0 0 rgba(255,255,255,0.7)",
            pointerEvents: "none",
          }}
        />
        <input
          type="range"
          min={min}
          max={max}
          step={step}
          value={value}
          onChange={(e) => onChange(Number(e.target.value))}
          className="absolute inset-0 w-full h-full opacity-0 cursor-pointer"
        />
      </div>
    </div>
  );
}
