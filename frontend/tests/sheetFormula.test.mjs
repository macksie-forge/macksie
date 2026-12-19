import test from "node:test";
import assert from "node:assert/strict";
import { evaluateSheet, toCsv, fromCsv, display } from "../src/api/sheetFormula.js";

test("arithmetic, references and ranges add up", () => {
  const v = evaluateSheet({ A1: "2", A2: "3", A3: "=A1+A2*2", B1: "=SUM(A1:A3)", B2: "=AVERAGE(A1:A2)", B3: "=(A1+A2)^2", C1: "=10%", C2: "=-A1" });
  assert.equal(v.A3, 8);
  assert.equal(v.B1, 13);
  assert.equal(v.B2, 2.5);
  assert.equal(v.B3, 25);
  assert.equal(v.C1, 0.1);
  assert.equal(v.C2, -2);
});

test("text, logic and the everyday functions", () => {
  const v = evaluateSheet({ A1: "Ann", A2: "5", B1: '=A1&" has "&A2', B2: '=IF(A2>3,"big","small")', B3: "=UPPER(A1)", B4: "=LEN(A1)", B5: "=ROUND(2.456,2)", B6: '=COUNTIF(A1:A2,">1")', B7: '=SUMIF(A2:A2,">1")', B8: "=MAX(A2,9)", B9: "=AND(TRUE,A2>1)" });
  assert.equal(v.B1, "Ann has 5");
  assert.equal(v.B2, "big");
  assert.equal(v.B3, "ANN");
  assert.equal(v.B4, 3);
  assert.equal(v.B5, 2.46);
  assert.equal(v.B6, 1);
  assert.equal(v.B7, 5);
  assert.equal(v.B8, 9);
  assert.equal(v.B9, true);
});

test("errors show, never crash", () => {
  const v = evaluateSheet({ A1: "=A2", A2: "=A1", B1: "=1/0", B2: "=NOPE(1)", B3: "=SUM(", B4: "=B1+1", B5: '="x"*2' });
  assert.equal(v.A1, "#CYCLE!");
  assert.equal(v.A2, "#CYCLE!");
  assert.equal(v.B1, "#DIV/0!");
  assert.equal(v.B2, "#NAME?");
  assert.equal(v.B3, "#ERROR!");
  assert.equal(v.B4, "#DIV/0!", "an error flows to what depends on it");
  assert.equal(v.B5, "#VALUE!");
});

test("CSV travels both ways", () => {
  const cells = fromCsv('name,amount\n"Smith, J",4\nLee,"=B2*2"\n');
  assert.equal(cells.A2, "Smith, J");
  assert.equal(cells.B3, "=B2*2");
  const csv = toCsv(cells, 10, 3);
  assert.equal(csv, 'name,amount,\n"Smith, J",4,\nLee,8,');
  assert.equal(display(0.1 + 0.2), "0.3");
});
