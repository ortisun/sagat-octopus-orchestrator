import { describe, expect, it } from 'vitest';
import schema from '../../../../../contracts/workflow.schema.json';
import { NODE_KINDS, kindOf } from './registry';

interface Entry {
  $ref?: string;
  required?: string[];
  properties?: { type?: { const?: string } };
  allOf?: Entry[];
  oneOf?: Entry[];
}
const defs: Record<string, Entry> = schema.$defs as unknown as Record<string, Entry>;
function parts(item: Entry): Entry[] {
  if (item.$ref) return parts(defs[item.$ref.split('/').at(-1)!]!);
  return [item, ...(item.allOf ?? []).flatMap(parts)];
}
function checkRegistry(root: Entry[], body: Entry[]) {
  expect(new Set(NODE_KINDS.map(k => k.type)).size).toBe(NODE_KINDS.length);
  for (const [scope, entries] of [['root', root], ['body', body]] as const) {
    const names = entries.map(entry => parts(entry).find(p => p.properties?.type?.const)?.properties?.type?.const);
    expect(NODE_KINDS.filter(k => k.scopes.includes(scope)).map(k => k.type).sort()).toEqual(names.sort());
    for (const entry of entries) {
      const fields = parts(entry);
      const kind = kindOf(fields.find(p => p.properties?.type?.const)!.properties!.type!.const!)!;
      const covered = ['id', 'type', ...kind.fields.map(f => f.name), ...kind.handles.map(h => h.field), ...(kind.custom ?? [])];
      expect(covered).toEqual(expect.arrayContaining(fields.flatMap(p => p.required ?? [])));
      expect(kind.make('a').type).toBe(kind.type);
      expect(kind.note).toBeTruthy();
    }
  }
}
describe('workflow schema coverage', () => {
  it('registry_matches_the_schema', () => checkRegistry(defs['node']!.oneOf!, defs['bodyNode']!.oneOf!));
  it('a_schema_with_a_new_kind_fails_the_registry_test', () => {
    expect(() => checkRegistry([...defs['node']!.oneOf!, { properties: { type: { const: 'future' } } }], defs['bodyNode']!.oneOf!)).toThrow();
  });
});
