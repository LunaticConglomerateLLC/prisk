# libgit2: `git_merge_base` leaks on a read error

This is the prepared, unfiled upstream report for the leak described in
[fuzzing](../fuzzing.md#leaks-that-leaksanitizer-reports-in-gitobjects). A search
of libgit2's issues and pull requests on 2026-12-15 (`paint_down_to_common`,
`git_pqueue` leak, `git_merge_base` leak) found no existing report. It has not
been filed: that needs approval, and it is a public post on another project's
tracker.

## Title

`paint_down_to_common` leaks its priority queue (and result list) when a commit cannot be parsed

## Body

`git_merge_base` leaks memory when a commit it must walk cannot be read.
`paint_down_to_common` (`src/libgit2/merge.c`) initialises a priority queue with
`git_pqueue_init`, then returns early (`return -1` or `return error`) from
several places without calling `git_pqueue_free`. If a commit was already added to
`result` before the failure, that `git_commit_list` is leaked as well. On success
the queue is freed, so only error paths leak.

Seen with libgit2 1.9.7 (the release in `libgit2-sys 0.18.8+1.9.7`) and with the
current `main` (2c4d6972d33a, 2026-12-12), whose `paint_down_to_common` has the
same structure. Found by fuzzing a Rust program that calls `git_merge_base` on
damaged repositories; each failed call leaked 64 bytes.

### Reproduction

`repro.c` creates a bare repository with three commits (root, and two children of
the root), deletes the root's loose object, and calls `git_merge_base` on the two
children. The call fails because the root cannot be read; AddressSanitizer's
LeakSanitizer reports the queue.

```c
#include <git2.h>
#include <stdio.h>

#define CHECK(call) do { if ((call) < 0) { \
	fprintf(stderr, "%s failed: %s\n", #call, git_error_last()->message); return 2; } } while (0)

static int commit(git_oid *out, git_repository *repo, const char *name, git_time_t when,
	git_commit *parent)
{
	git_signature *sig;
	git_treebuilder *builder;
	git_oid tree_id;
	git_tree *tree;
	const git_commit *parents[1] = { parent };

	CHECK(git_signature_new(&sig, name, "a@example.com", when, 0));
	CHECK(git_treebuilder_new(&builder, repo, NULL));
	CHECK(git_treebuilder_write(&tree_id, builder));
	git_treebuilder_free(builder);
	CHECK(git_tree_lookup(&tree, repo, &tree_id));
	CHECK(git_commit_create(out, repo, NULL, sig, sig, NULL, name, tree,
		parent ? 1 : 0, parents));
	git_tree_free(tree);
	git_signature_free(sig);
	return 0;
}

int main(void)
{
	git_repository *repo;
	git_oid root, left, right, base;
	git_commit *root_commit;
	char hex[GIT_OID_MAX_HEXSIZE + 1], path[512];

	git_libgit2_init();
	CHECK(git_repository_init(&repo, "repo", 1));
	if (commit(&root, repo, "root", 1, NULL)) return 2;
	CHECK(git_commit_lookup(&root_commit, repo, &root));
	if (commit(&left, repo, "left", 2, root_commit)) return 2;
	if (commit(&right, repo, "right", 3, root_commit)) return 2;
	git_commit_free(root_commit);

	git_oid_tostr(hex, sizeof hex, &root);
	snprintf(path, sizeof path, "repo/objects/%.2s/%s", hex, hex + 2);
	if (remove(path) != 0) { perror("remove"); return 2; }

	fprintf(stderr, "git_merge_base returned %d\n",
		git_merge_base(&base, repo, &left, &right));
	git_repository_free(repo);
	git_libgit2_shutdown();
	return 0;
}
```

Build libgit2 and the program with AddressSanitizer, then run it in an empty
directory:

```sh
cmake -S libgit2 -B build -DBUILD_SHARED_LIBS=OFF -DBUILD_TESTS=OFF -DBUILD_CLI=OFF \
  -DUSE_SSH=OFF -DUSE_HTTPS=OFF -DREGEX_BACKEND=builtin -DUSE_BUNDLED_ZLIB=ON \
  -DCMAKE_BUILD_TYPE=Debug -DCMAKE_C_FLAGS="-fsanitize=address -fno-omit-frame-pointer -g"
cmake --build build -j
gcc -fsanitize=address -g -Ilibgit2/include repro.c build/libgit2.a -lpthread -o repro
./repro
```

### Result

```
git_merge_base returned -3
==ERROR: LeakSanitizer: detected memory leaks
Direct leak of 64 byte(s) in 1 object(s) allocated from:
    #4 resize_vector src/util/vector.c:38
    #5 git_vector_init src/util/vector.c:116
    #6 git_pqueue_init src/util/pqueue.c:22
    #7 paint_down_to_common src/libgit2/merge.c:393
    #8 git_merge__bases_many src/libgit2/merge.c:544
    #9 merge_bases src/libgit2/merge.c:245
    #10 git_merge_base src/libgit2/merge.c:271
SUMMARY: AddressSanitizer: 64 byte(s) leaked in 1 allocation(s).
```

Reproduced the same way on 1.9.7 (`merge.c:393`) and on `main` (`merge.c:392`).
Verified on aarch64 Linux (Debian 12, gcc 12) on 2026-12-15.

### Suggested fix

Route every exit of `paint_down_to_common` after `git_pqueue_init` through one
label that calls `git_pqueue_free(&list)` and, on error, `git_commit_list_free(&result)`,
as `remove_redundant` in the same file already does with `goto done`.

## Filing

Not done. When the maintainer approves, from the repository root (the body is the `## Body` section
(explanation, reproduction, result and suggested fix); review it before posting because it is a public post on another project's tracker):

```sh
awk '/^## Body$/{f=1;next} /^## /{f=0} f' docs/architecture/upstream/libgit2-merge-base-leak.md > "$TMPDIR/libgit2-body.md"
gh issue create --repo libgit2/libgit2 \
  --title 'paint_down_to_common leaks its priority queue (and result list) when a commit cannot be parsed' \
  --body-file "$TMPDIR/libgit2-body.md"
```

Then replace "unfiled" in the first paragraph with the issue URL. The disposition does not depend on the answer: `prisk facts`
runs one analysis per process, stops at the first acquisition error and loses at most 64 bytes once (see
[fuzzing](../fuzzing.md#leaks-that-leaksanitizer-reports-in-gitobjects)).

