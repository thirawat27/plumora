/* What Luminus takes from the C library, and the one of Alpine does not have. It stands before each file of Luminus, so it
 * includes nothing: the file itself says first what it wants from the headers. */
long syscall(long number, ...);

static inline int close_range(unsigned int first, unsigned int last, int flags) {
	/* The call has this number on all computers. */
	return (int)syscall(436L, first, last, flags);
}
