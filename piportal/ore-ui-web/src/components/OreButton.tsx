"use client";

import React from "react";

export type OreButtonVariant =
  | "primary"
  | "secondary"
  | "neutral"
  | "destructive"
  | "realms"
  | "gold"
  | "legends"
  | "dungeons"
  | "ghost";

export type OreButtonSize = "sm" | "md" | "lg" | "hero";

export interface OreButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: OreButtonVariant;
  size?: OreButtonSize;
  fullWidth?: boolean;
  loading?: boolean;
  href?: string;
  target?: string;
  rel?: string;
}

export function OreButton({
  variant = "primary",
  size = "md",
  fullWidth = false,
  loading = false,
  href,
  target,
  rel,
  className = "",
  disabled,
  children,
  type = "button",
  ...rest
}: OreButtonProps) {
  const variantClass = variant === "primary" ? "" : `ore-btn--${variant}`;
  const sizeClass = `ore-btn--${size}`;
  const classes = `ore-btn ore-focus-ring ${sizeClass} ${variantClass} ${
    fullWidth ? "w-full" : ""
  } ${className}`.trim();

  if (href && !disabled) {
    return (
      <a href={href} target={target} rel={rel} className={classes}>
        {children}
      </a>
    );
  }

  return (
    <button
      type={type}
      disabled={disabled || loading}
      className={classes}
      {...rest}
    >
      {loading && (
        <span
          aria-hidden="true"
          className="inline-block w-3 h-3 border-2 border-current border-t-transparent animate-spin"
        />
      )}
      {children}
    </button>
  );
}

export interface OreIconButtonProps
  extends Omit<React.ButtonHTMLAttributes<HTMLButtonElement>, "children"> {
  variant?: OreButtonVariant;
  size?: OreButtonSize;
  icon: React.ReactNode;
  label: string;
}

/** Strictly square Bedrock 3D IconButton (`36px` sm / `44px` md matching OreInput / `52px` lg). */
export function OreIconButton({
  variant = "neutral",
  size = "sm",
  icon,
  label,
  className = "",
  type = "button",
  ...rest
}: OreIconButtonProps) {
  const variantClass = variant === "primary" ? "" : `ore-btn--${variant}`;
  const sizeClass = `ore-btn--${size}`;
  return (
    <button
      type={type}
      aria-label={label}
      title={label}
      className={`ore-btn ore-icon-btn ore-focus-ring ${sizeClass} ${variantClass} ${className}`.trim()}
      {...rest}
    >
      {icon}
    </button>
  );
}
