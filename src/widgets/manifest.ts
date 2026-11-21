export const PERMISSIONS = ["active-app", "read-shortcuts", "read-progress", "show-tip"] as const;
export type Permission = (typeof PERMISSIONS)[number];

export interface WidgetManifest {
  schema: 1;
  id: string;
  name: string;
  version: string;
  author: string;
  description: string;
  entry: string;
  permissions: Permission[];
  size: { w: number; h: number };
}

const fields = ["schema", "id", "name", "version", "author", "description", "entry", "permissions", "size"] as const;
const permissionSet = new Set<string>(PERMISSIONS);
const semver = /^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$/;

export function validateManifest(x: unknown): { ok: true; manifest: WidgetManifest } | { ok: false; errors: string[] } {
  const errors: string[] = [];
  if (!x || typeof x !== "object" || Array.isArray(x)) return { ok: false, errors: ["manifest must be an object"] };
  const value = x as Record<string, unknown>;
  for (const key of Object.keys(value)) if (!fields.includes(key as typeof fields[number])) errors.push(`unknown field: ${key}`);
  if (value.schema !== 1) errors.push("schema must be 1");
  if (typeof value.id !== "string" || !/^[a-z0-9-]{3,40}$/.test(value.id)) errors.push("id must be 3-40 lowercase letters, numbers, or hyphens");
  for (const key of ["name", "author", "description"] as const) if (typeof value[key] !== "string" || !value[key]) errors.push(`${key} must be a non-empty string`);
  if (typeof value.version !== "string" || !semver.test(value.version)) errors.push("version must be semantic versioning like 1.0.0");
  if (typeof value.entry !== "string" || value.entry.startsWith("/") || value.entry.includes("..") || /^[a-z][a-z\d+.-]*:/i.test(value.entry) || !value.entry.endsWith(".html")) {
    errors.push("entry must be a relative .html path without '..', a leading '/', or a URL scheme");
  }
  if (!Array.isArray(value.permissions)) errors.push("permissions must be an array");
  else for (const permission of value.permissions) if (typeof permission !== "string" || !permissionSet.has(permission)) errors.push(`unknown permission: ${String(permission)}`);
  const size = value.size;
  if (!size || typeof size !== "object" || Array.isArray(size)) errors.push("size must contain width and height");
  else {
    const { w, h } = size as Record<string, unknown>;
    if (typeof w !== "number" || !Number.isFinite(w) || w < 120 || w > 600) errors.push("size width must be between 120 and 600");
    if (typeof h !== "number" || !Number.isFinite(h) || h < 60 || h > 400) errors.push("size height must be between 60 and 400");
  }
  if (errors.length) return { ok: false, errors };
  return { ok: true, manifest: value as unknown as WidgetManifest };
}
