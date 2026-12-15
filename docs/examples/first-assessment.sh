# Create a small repository with a base commit and a change on a branch.
git init --quiet --initial-branch=main demo
cd demo
mkdir src tests
printf '{"dependencies":{"left-pad":"1.0.0"}}\n' > package.json
printf '{}\n' > package-lock.json
printf 'export function add(a, b) { return a + b; }\n' > src/math.js
printf 'expect(add(1, 2)).toBe(3);\nexpect(add(2, 2)).toBe(4);\n' > tests/math.test.js
git add . && git commit --quiet -m "base"
git switch --quiet -c feature
printf '{"dependencies":{"left-pad":"1.3.0"}}\n' > package.json
printf 'export function add(a, b, c = 0) { return a + b + c; }\n' > src/math.js
printf 'expect(add(1, 2)).toBe(3);\n' > tests/math.test.js
printf 'main()\n' > tool.lua
git add . && git commit --quiet -m "change"

# Ask PRisk what changed between the two references.
prisk facts --base main --head feature --format text
