// "make it structurally impossible, to drop this shit."
// "i want to prevent entire categories of error dropping and swallowing from occuring for most of the codebase where it makes sense."
// 「[Opus 5.6] What crates/laye-refuses is to the Rust, this is to what stands beside it: a catch that does not look」
// 「[Opus 5.6] at what it caught is refused.」

import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";
import ts from "typescript";

function names(node: ts.Node, name: string): boolean {
  if (ts.isIdentifier(node) && node.text === name) return true;
  return ts.forEachChild(node, (child) => names(child, name) || undefined) ?? false;
}

const looksAt = (taken: ts.BindingName | undefined, body: ts.Node) => taken !== undefined && ts.isIdentifier(taken) && names(body, taken.text);

export function loses(file: string, text: string): string[] {
  const source = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true);
  const found: string[] = [];
  const at = (node: ts.Node, why: string) => found.push(`${file}:${source.getLineAndCharacterOfPosition(node.getStart()).line + 1}: ${why}`);
  const handed = (by: ts.Expression) => {
    if ((ts.isArrowFunction(by) || ts.isFunctionExpression(by)) && !looksAt(by.parameters[0]?.name, by.body)) at(by, "it is handed why, and drops it");
  };
  const look = (node: ts.Node): void => {
    if (ts.isCatchClause(node) && !looksAt(node.variableDeclaration?.name, node.block)) at(node, "it caught why, and drops it");
    if (ts.isCallExpression(node) && ts.isPropertyAccessExpression(node.expression)) {
      const [first, second] = node.arguments;
      if (node.expression.name.text === "catch" && first) handed(first);
      if (node.expression.name.text === "then" && second) handed(second);
    }
    ts.forEachChild(node, look);
  };
  look(source);
  return found;
}

test("a catch that does not look at what it caught is refused", () => {
  const dropped = ["try { a() } catch {}", "try { a() } catch (why) { b() }", "a().catch(() => null)", "a().catch((why) => null)", "a().then(b, () => null)"];
  for (const text of dropped) assert.equal(loses("a.ts", text).length, 1, text);
  const said = ["try { a() } catch (why) { tells(why) }", "a().catch((why) => tells(why))", "a().catch(tells)", "a().then(b)"];
  for (const text of said) assert.deepEqual(loses("a.ts", text), [], text);
});

test("nothing beside C's Rust loses an error", () => {
  const files = readdirSync(import.meta.dirname).filter((name) => name.endsWith(".ts") && !name.endsWith(".test.ts"));
  assert.ok(files.length > 1);
  const lost = files.flatMap((name) => loses(name, readFileSync(`${import.meta.dirname}/${name}`, "utf8")));
  assert.deepEqual(lost, []);
});
