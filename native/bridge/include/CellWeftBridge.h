#ifndef CELLWEFT_BRIDGE_H
#define CELLWEFT_BRIDGE_H
#ifdef __cplusplus
extern "C" {
#endif
/* UTF-8, synchronous. Use the same UI thread for a session's entire lifetime.
 * The caller must release every non-null result exactly once. */
char *cellweft_exchange(const char *request);
void cellweft_free(char *reply);
#ifdef __cplusplus
}
#endif
#endif
